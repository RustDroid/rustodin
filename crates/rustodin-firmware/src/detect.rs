//! File type detection from content.

use rustodin_pit::MAGIC as PIT_MAGIC;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Tar,
    Zip,
    Lz4,
    Sparse,
    Boot,
    VendorBoot,
    Vbmeta,
    Elf,
    Ext4,
    Erofs,
    Pit,
    Unknown,
}

/// Enough to see every signature below, the furthest being ext4 at 1080.
pub const HEAD_LEN: usize = 4096;

impl Format {
    /// Looks at the first bytes only. Names and extensions are irrelevant here.
    #[must_use]
    pub fn of(head: &[u8]) -> Self {
        let starts = |magic: &[u8]| head.starts_with(magic);
        if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
            Self::Zip
        } else if starts(&crate::lz4::MAGIC.to_le_bytes()) {
            Self::Lz4
        } else if starts(&crate::sparse::MAGIC.to_le_bytes()) {
            Self::Sparse
        } else if starts(b"ANDROID!") {
            Self::Boot
        } else if starts(b"VNDRBOOT") {
            Self::VendorBoot
        } else if starts(b"AVB0") {
            Self::Vbmeta
        } else if starts(b"\x7fELF") {
            Self::Elf
        } else if starts(&PIT_MAGIC.to_le_bytes()) {
            Self::Pit
        } else if is_tar(head) {
            Self::Tar
        } else if head.get(1080..1082) == Some(&[0x53, 0xEF]) {
            Self::Ext4
        } else if head.get(1024..1028) == Some(&[0xE2, 0xE1, 0xF5, 0xE0]) {
            Self::Erofs
        } else {
            Self::Unknown
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tar => "TAR",
            Self::Zip => "ZIP",
            Self::Lz4 => "LZ4",
            Self::Sparse => "Android sparse",
            Self::Boot => "Android boot",
            Self::VendorBoot => "Android vendor boot",
            Self::Vbmeta => "AVB metadata",
            Self::Elf => "ELF",
            Self::Ext4 => "ext4",
            Self::Erofs => "EROFS",
            Self::Pit => "PIT",
            Self::Unknown => "RAW",
        }
    }
}

/// Validates the header checksum, so that a random file with "ustar" at the
/// right place is not mistaken for an archive.
fn is_tar(head: &[u8]) -> bool {
    let Some(header) = head.get(..512) else {
        return false;
    };
    if header[0] == 0 {
        return false;
    }
    let Some(stored) = octal(&header[148..156]) else {
        return false;
    };
    let sum: u64 = header
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if (148..156).contains(&i) {
                32
            } else {
                u64::from(*b)
            }
        })
        .sum();
    sum == stored
}

fn octal(field: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(field).ok()?;
    let digits = text.trim_matches(|c: char| c == '\0' || c == ' ');
    u64::from_str_radix(digits, 8).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_signatures() {
        assert_eq!(Format::of(b"PK\x03\x04rest"), Format::Zip);
        assert_eq!(Format::of(&[0x04, 0x22, 0x4D, 0x18]), Format::Lz4);
        assert_eq!(Format::of(&[0x3A, 0xFF, 0x26, 0xED]), Format::Sparse);
        assert_eq!(Format::of(b"ANDROID!\0\0"), Format::Boot);
        assert_eq!(Format::of(&[0x76, 0x98, 0x34, 0x12]), Format::Pit);
        assert_eq!(Format::of(b""), Format::Unknown);
        let mut ext4 = vec![0u8; 2048];
        ext4[1080] = 0x53;
        ext4[1081] = 0xEF;
        assert_eq!(Format::of(&ext4), Format::Ext4);
    }

    #[test]
    fn a_tar_needs_a_valid_checksum() {
        let mut header = tar::Header::new_gnu();
        header.set_path("boot.img").unwrap();
        header.set_size(3);
        header.set_mode(0o644);
        header.set_cksum();
        let mut block = header.as_bytes().to_vec();
        assert_eq!(Format::of(&block), Format::Tar);
        block[0] ^= 1;
        assert_eq!(Format::of(&block), Format::Unknown);
    }
}
