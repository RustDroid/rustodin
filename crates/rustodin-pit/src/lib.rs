//! Read-only parser for Samsung Partition Information Tables.
//!
//! Layout and field names follow the public `samsung-docs` description; see
//! `PROTOCOL.md`. Rustodin reads a PIT to learn where each image belongs. It
//! never sends one to a device.

mod signer;

pub use signer::{SIGNER_MAGIC, SignerInfo};

use rustodin_core::format::c_string;
use serde::Serialize;

pub const MAGIC: u32 = 0x1234_9876;
const HEADER_LEN: usize = 28;
const ENTRY_LEN: usize = 132;
/// Device type of UFS storage. Named in the fork of Heimdall that Grimler keeps.
const UFS: u32 = 8;
/// Real tables have fewer than 150 entries. The cap bounds memory on bad input.
const MAX_ENTRIES: u32 = 1024;
/// Devices usually report 16 KiB.
pub const MAX_LEN: usize = HEADER_LEN + MAX_ENTRIES as usize * ENTRY_LEN + 4096;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PitError {
    #[error("not a PIT: expected magic 0x12349876, found 0x{0:08x}")]
    BadMagic(u32),
    #[error("the PIT is truncated: {needed} bytes needed, {found} present")]
    Truncated { needed: usize, found: usize },
    #[error("the PIT declares {0} partitions, more than the supported {MAX_ENTRIES}")]
    TooManyEntries(u32),
    #[error("the PIT has no partitions")]
    Empty,
}

/// Which of the two known layouts gives meaning to four of the entry fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PitVersion {
    /// Attributes, update attributes, block size, block count.
    V1,
    /// Partition type, file system, start block, block count.
    V2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryType {
    /// Application processor. Called "phone" in older tools.
    Ap,
    /// Modem.
    Cp,
    Other(u32),
}

impl BinaryType {
    #[must_use]
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Ap,
            1 => Self::Cp,
            other => Self::Other(other),
        }
    }

    #[must_use]
    pub const fn raw(self) -> u32 {
        match self {
            Self::Ap => 0,
            Self::Cp => 1,
            Self::Other(raw) => raw,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PitEntry {
    pub binary_type: BinaryType,
    pub device_type: u32,
    pub id: u32,
    /// Attributes (V1) or partition type (V2).
    pub attributes: u32,
    /// Update attributes (V1) or file system (V2).
    pub update_attributes: u32,
    /// Block size (V1) or start block (V2).
    pub block_size_or_start: u32,
    pub block_count: u32,
    /// Zero in older tables. On UFS, the number of the storage area (LUN).
    pub file_offset: u32,
    pub file_size: u32,
    pub name: String,
    pub file_name: String,
    pub delta_name: String,
}

impl PitEntry {
    /// The most bytes this partition could hold, or `None` when the table does
    /// not say.
    ///
    /// The unit of `block_count` is not documented for every storage type. The
    /// largest unit in use, 4096 bytes, gives an upper bound: an image above it
    /// certainly does not fit, while one below it is not proven to fit.
    #[must_use]
    pub fn capacity_upper_bound(&self, version: PitVersion) -> Option<u64> {
        if self.block_count == 0 {
            return None;
        }
        let unit = match version {
            PitVersion::V1 => u64::from(self.block_size_or_start).max(4096),
            PitVersion::V2 => 4096,
        };
        u64::from(self.block_count).checked_mul(unit)
    }

    /// Whether this is the second copy that a device keeps of `main`: the same
    /// file and either the name plus `BAK`, or the same partition at the same
    /// place of a later storage area.
    fn is_copy_of(&self, main: &Self, version: PitVersion) -> bool {
        let backup = self.name.strip_suffix("BAK") == Some(main.name.as_str());
        let twin = version == PitVersion::V2
            && self.device_type == UFS
            && self.device_type == main.device_type
            && self.binary_type == main.binary_type
            && self.name == main.name
            && self.file_offset > main.file_offset
            && self.block_size_or_start == main.block_size_or_start
            && self.block_count == main.block_count;
        // The device receives the identifier and not the name.
        self.id != main.id
            && self.file_name == main.file_name
            && main.binary_type == BinaryType::Ap
            && (backup || twin)
    }

    #[must_use]
    pub fn device_type_label(&self, version: PitVersion) -> &'static str {
        match (version, self.device_type) {
            (_, 0) => "OneNAND",
            (_, 1) => "NAND",
            (PitVersion::V1, 2) => "moviNAND",
            (PitVersion::V2, 2) => "eMMC",
            (PitVersion::V2, 3) => "SPI",
            (PitVersion::V2, 4) => "IDE",
            (PitVersion::V2, 5) => "NAND x16",
            (PitVersion::V2, UFS) => "UFS",
            _ => "?",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pit {
    pub version: PitVersion,
    pub gang_name: String,
    pub project_name: String,
    pub reserved: u32,
    pub entries: Vec<PitEntry>,
    pub signer: Option<SignerInfo>,
}

impl Pit {
    pub fn parse(data: &[u8]) -> Result<Self, PitError> {
        let magic = u32_at(data, 0)?;
        if magic != MAGIC {
            return Err(PitError::BadMagic(magic));
        }
        let count = u32_at(data, 4)?;
        if count == 0 {
            return Err(PitError::Empty);
        }
        if count > MAX_ENTRIES {
            return Err(PitError::TooManyEntries(count));
        }
        let end = HEADER_LEN + count as usize * ENTRY_LEN;
        if data.len() < end {
            return Err(PitError::Truncated {
                needed: end,
                found: data.len(),
            });
        }
        let (raw_entries, _) = data[HEADER_LEN..end].as_chunks::<ENTRY_LEN>();
        let entries = raw_entries
            .iter()
            .map(|raw| parse_entry(raw))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            version: detect_version(&entries),
            gang_name: c_string(&data[8..16]),
            project_name: c_string(&data[16..24]),
            reserved: u32_at(data, 24)?,
            entries,
            signer: SignerInfo::find(&data[end..]),
        })
    }

    /// Finds the partition an image belongs to.
    ///
    /// The table stores the flash file name (`boot.img`), and packages may hold
    /// the same file compressed (`boot.img.lz4`). Matching is otherwise exact:
    /// guessing by similarity could write an image to the wrong partition. For
    /// the same reason, a name claimed by two partitions belongs to neither,
    /// unless the others are copies of one of them. Then it belongs to the main
    /// one: `ABOOT` and not `ABOOTBAK` on an SM-A015M, and the `XBL` of the
    /// first of the two boot areas on an SM-G781B.
    #[must_use]
    pub fn target_for(&self, file_name: &str) -> Option<&PitEntry> {
        let plain = file_name.strip_suffix(".lz4").unwrap_or(file_name);
        let found: Vec<&PitEntry> = self
            .entries
            .iter()
            .filter(|entry| {
                !entry.file_name.is_empty()
                    && (entry.file_name == plain || entry.file_name == file_name)
            })
            .collect();
        found.iter().copied().find(|main| {
            found
                .iter()
                .all(|other| std::ptr::eq(*other, *main) || other.is_copy_of(main, self.version))
        })
    }

    /// Whether the device keeps a second copy of this partition, which a flash
    /// leaves as it is.
    #[must_use]
    pub fn has_copy(&self, main: &PitEntry) -> bool {
        !main.file_name.is_empty()
            && self
                .entries
                .iter()
                .any(|other| other.is_copy_of(main, self.version))
    }

    /// Partitions that differ between two tables, by name.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (own, theirs) in [(self, other), (other, self)] {
            for entry in &own.entries {
                // Names can repeat, so the first one is not always the match.
                let same = theirs.entries.iter().any(|e| {
                    e.name == entry.name && e.id == entry.id && e.block_count == entry.block_count
                });
                if !same && !names.contains(&entry.name) {
                    names.push(entry.name.clone());
                }
            }
        }
        names
    }

    /// Serializes the table. Used by the simulator and by tests to build PITs;
    /// no code path sends the result to a real device.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.entries.len() * ENTRY_LEN);
        out.extend(MAGIC.to_le_bytes());
        out.extend((self.entries.len() as u32).to_le_bytes());
        push_padded(&mut out, &self.gang_name, 8);
        push_padded(&mut out, &self.project_name, 8);
        out.extend(self.reserved.to_le_bytes());
        for e in &self.entries {
            for value in [
                e.binary_type.raw(),
                e.device_type,
                e.id,
                e.attributes,
                e.update_attributes,
                e.block_size_or_start,
                e.block_count,
                e.file_offset,
                e.file_size,
            ] {
                out.extend(value.to_le_bytes());
            }
            for text in [&e.name, &e.file_name, &e.delta_name] {
                push_padded(&mut out, text, 32);
            }
        }
        out
    }
}

/// In V1 the field holds one block size shared by every entry. In V2 it is the
/// start block, which necessarily varies.
fn detect_version(entries: &[PitEntry]) -> PitVersion {
    let varies = entries
        .windows(2)
        .any(|w| w[0].block_size_or_start != w[1].block_size_or_start);
    if varies {
        PitVersion::V2
    } else {
        PitVersion::V1
    }
}

fn parse_entry(raw: &[u8]) -> Result<PitEntry, PitError> {
    Ok(PitEntry {
        binary_type: BinaryType::from_raw(u32_at(raw, 0)?),
        device_type: u32_at(raw, 4)?,
        id: u32_at(raw, 8)?,
        attributes: u32_at(raw, 12)?,
        update_attributes: u32_at(raw, 16)?,
        block_size_or_start: u32_at(raw, 20)?,
        block_count: u32_at(raw, 24)?,
        file_offset: u32_at(raw, 28)?,
        file_size: u32_at(raw, 32)?,
        name: c_string(&raw[36..68]),
        file_name: c_string(&raw[68..100]),
        delta_name: c_string(&raw[100..132]),
    })
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, PitError> {
    data.get(offset..offset + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(PitError::Truncated {
            needed: offset + 4,
            found: data.len(),
        })
}

fn push_padded(out: &mut Vec<u8>, text: &str, len: usize) {
    let bytes = text.as_bytes();
    let used = bytes.len().min(len);
    out.extend(&bytes[..used]);
    out.extend(std::iter::repeat_n(0, len - used));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u32, name: &str, file: &str, start: u32, blocks: u32) -> PitEntry {
        PitEntry {
            binary_type: BinaryType::Ap,
            device_type: 2,
            id,
            attributes: 5,
            update_attributes: 1,
            block_size_or_start: start,
            block_count: blocks,
            file_offset: 0,
            file_size: 0,
            name: name.into(),
            file_name: file.into(),
            delta_name: String::new(),
        }
    }

    fn sample() -> Pit {
        Pit {
            version: PitVersion::V2,
            gang_name: "COM_TAR2".into(),
            project_name: "TEST".into(),
            reserved: 0,
            entries: vec![
                entry(1, "BOOT", "boot.img", 0, 100),
                entry(2, "RECOVERY", "recovery.img", 100, 200),
                entry(3, "USERDATA", "userdata.img", 300, 0),
                entry(4, "EFS", "", 900, 10),
            ],
            signer: None,
        }
    }

    #[test]
    fn round_trips() {
        let pit = sample();
        assert_eq!(Pit::parse(&pit.to_bytes()).unwrap(), pit);
    }

    #[test]
    fn tolerates_the_padding_devices_append() {
        let mut data = sample().to_bytes();
        data.resize(16 * 1024, 0);
        assert_eq!(Pit::parse(&data).unwrap(), sample());
    }

    #[test]
    fn equal_block_sizes_mean_version_one() {
        let mut pit = sample();
        for entry in &mut pit.entries {
            entry.block_size_or_start = 512;
        }
        assert_eq!(Pit::parse(&pit.to_bytes()).unwrap().version, PitVersion::V1);
    }

    #[test]
    fn matches_files_exactly_with_or_without_lz4() {
        let pit = sample();
        assert_eq!(pit.target_for("boot.img").unwrap().name, "BOOT");
        assert_eq!(pit.target_for("boot.img.lz4").unwrap().name, "BOOT");
        assert!(pit.target_for("vendor_boot.img").is_none());
        assert!(pit.target_for("BOOT.IMG").is_none());
        assert!(
            pit.target_for("").is_none(),
            "partitions without a file must never match"
        );
    }

    #[test]
    fn capacity_is_unknown_when_the_table_says_zero() {
        let pit = sample();
        assert_eq!(
            pit.entries[0].capacity_upper_bound(pit.version),
            Some(409_600)
        );
        assert_eq!(pit.entries[2].capacity_upper_bound(pit.version), None);
    }

    #[test]
    fn rejects_damaged_tables() {
        let good = sample().to_bytes();
        assert_eq!(
            Pit::parse(&[]),
            Err(PitError::Truncated {
                needed: 4,
                found: 0
            })
        );
        assert!(matches!(
            Pit::parse(&good[..60]),
            Err(PitError::Truncated { .. })
        ));
        let mut bad = good.clone();
        bad[0] = 0;
        assert!(matches!(Pit::parse(&bad), Err(PitError::BadMagic(_))));
        let mut bad = good.clone();
        bad[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Pit::parse(&bad), Err(PitError::TooManyEntries(u32::MAX)));
        let mut bad = good;
        bad[4..8].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(Pit::parse(&bad), Err(PitError::Empty));
    }

    #[test]
    fn never_panics_on_mutated_input() {
        let good = sample().to_bytes();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..20_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mut data = good.clone();
            let index = seed as usize % data.len();
            data[index] = (seed >> 32) as u8;
            data.truncate((seed >> 40) as usize % (data.len() + 1));
            let _ = Pit::parse(&data);
        }
    }

    #[test]
    fn differences_name_the_partitions() {
        let mut other = sample();
        other.entries[1].block_count = 999;
        other.entries.remove(3);
        assert_eq!(sample().differences(&other), ["RECOVERY", "EFS"]);
        assert!(sample().differences(&sample()).is_empty());
    }

    /// Found by the fuzzer.
    #[test]
    fn a_table_with_repeated_names_equals_itself() {
        let mut pit = sample();
        pit.entries[1].name = "BOOT".into();
        assert!(pit.differences(&pit).is_empty());
        assert_eq!(pit.differences(&sample()), ["BOOT", "RECOVERY"]);
    }

    #[test]
    fn a_file_claimed_by_two_partitions_has_no_destination() {
        let mut pit = sample();
        pit.entries[1].file_name = "boot.img".into();
        assert!(pit.target_for("boot.img").is_none());
        assert!(pit.target_for("boot.img.lz4").is_none());
    }

    /// The table of a real SM-A015M has ten of these pairs.
    #[test]
    fn a_backup_partition_does_not_compete_with_the_main_one() {
        let mut pit = sample();
        pit.entries
            .insert(0, entry(28, "BOOTBAK", "boot.img", 1000, 100));
        assert_eq!(pit.target_for("boot.img").unwrap().name, "BOOT");
        assert_eq!(pit.target_for("boot.img.lz4").unwrap().name, "BOOT");

        pit.entries.push(entry(29, "OTHER", "boot.img", 2000, 100));
        assert!(pit.target_for("boot.img").is_none(), "a third claim");

        let mut pit = sample();
        pit.entries[1].name = "BOOT".into();
        pit.entries[1].file_name = "boot.img".into();
        assert!(pit.target_for("boot.img").is_none(), "the same name twice");

        pit.entries[1].name = "BOOTBAK".into();
        assert!(pit.target_for("boot.img").is_some());
        assert!(pit.has_copy(&pit.entries[0]) && !pit.has_copy(&pit.entries[1]));
        pit.entries[1].id = pit.entries[0].id;
        assert!(pit.target_for("boot.img").is_none(), "the same identifier");
    }

    /// Part of the table of a real SM-G781B: the same two partitions in the
    /// boot areas 1 and 2.
    fn two_boot_areas() -> Pit {
        let mut pit = sample();
        pit.entries = [
            (23, "BOOT", "boot.img", 154_643, 16_384, 0),
            (38, "XBL", "xbl.elf", 6, 1024, 1),
            (39, "XBL_CONFIG", "xbl_config.elf", 1030, 64, 1),
            (40, "XBL", "xbl.elf", 6, 1024, 2),
            (41, "XBL_CONFIG", "xbl_config.elf", 1030, 64, 2),
            (49, "ABL", "abl.elf", 2822, 1024, 3),
        ]
        .map(|(id, name, file, start, blocks, area)| PitEntry {
            device_type: UFS,
            file_offset: area,
            ..entry(id, name, file, start, blocks)
        })
        .into();
        pit
    }

    #[test]
    fn of_two_boot_areas_the_first_one_receives_the_image() {
        let pit = two_boot_areas();
        for (file, id, copy) in [
            ("xbl.elf.lz4", 38, true),
            ("xbl.elf", 38, true),
            ("xbl_config.elf.lz4", 39, true),
            ("abl.elf.lz4", 49, false),
        ] {
            let target = pit.target_for(file).unwrap();
            assert_eq!((target.id, pit.has_copy(target)), (id, copy), "{file}");
        }
        assert!(!pit.has_copy(&pit.entries[3]), "the copy has no copy");
        assert_eq!(Pit::parse(&pit.to_bytes()).unwrap(), pit);

        let mut turned = pit.clone();
        turned.entries.swap(1, 3);
        assert_eq!(turned.target_for("xbl.elf").unwrap().id, 38, "by area");
    }

    #[test]
    fn a_repeated_name_that_is_not_an_exact_copy_has_no_destination() {
        type Change = fn(&mut PitEntry);
        let changes: [(&str, Change); 8] = [
            ("the same area", |e| e.file_offset = 1),
            ("another start", |e| e.block_size_or_start = 7),
            ("another size", |e| e.block_count = 1025),
            ("another storage", |e| e.device_type = 2),
            ("another processor", |e| e.binary_type = BinaryType::Cp),
            ("another name", |e| e.name = "XBL_B".into()),
            ("another case", |e| e.name = "xbl".into()),
            ("the same identifier", |e| e.id = 38),
        ];
        for (reason, change) in changes {
            let mut pit = two_boot_areas();
            change(&mut pit.entries[3]);
            assert!(pit.target_for("xbl.elf").is_none(), "{reason}");
            assert!(pit.target_for("xbl_config.elf").is_some(), "{reason}");
        }
        let mut pit = two_boot_areas();
        for entry in &mut pit.entries {
            entry.device_type = 2;
        }
        assert!(pit.target_for("xbl.elf").is_none(), "not UFS");
    }
}
