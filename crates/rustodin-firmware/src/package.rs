//! One firmware file and what is inside it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rustodin_core::{
    Confidence, FirmwareFact, FirmwareKind, FirmwareVersion, ModelNumber, Source, Sourced,
    model_in_old_version,
};
use rustodin_pit::{Pit, SignerInfo};

use crate::detect::HEAD_LEN;
use crate::origin::{Evidence, is_known};
use crate::{
    FirmwareError, Fit, Format, ImageReader, Job, Origin, Ramdisk, Target, avb, boot, classify,
    footer, limits, lz4,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    None,
    Lz4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Name inside the package, as stored.
    pub name: String,
    pub offset: u64,
    pub stored_len: u64,
    pub compression: Compression,
    /// Bytes after decompression, when known without decoding.
    pub image_len: Option<u64>,
    /// Bytes that the header of the image says it has, at least.
    pub promised_len: Option<u64>,
    pub content: Format,
    /// False for folders such as `meta-data/`, which are never written.
    pub flashable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Integrity {
    NotChecked,
    /// The digest recorded in the file matches. This is not proof of origin.
    Verified {
        md5: String,
    },
    Mismatch {
        expected: String,
        actual: String,
    },
    /// The file carries no digest to compare with.
    NoChecksum,
}

/// Something worth telling the user that is not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The name says one slot and the contents say another.
    NameDisagrees {
        claimed: FirmwareKind,
        found: FirmwareKind,
    },
}

#[derive(Debug, Clone)]
pub struct Package {
    pub path: PathBuf,
    pub len: u64,
    pub modified: Option<SystemTime>,
    pub format: Format,
    pub kind: Sourced<FirmwareKind>,
    pub images: Vec<Image>,
    pub integrity: Integrity,
    pub version: Option<Sourced<FirmwareVersion>>,
    pub facts: BTreeMap<FirmwareFact, Sourced<String>>,
    pub pit: Option<Pit>,
    /// Whether the images that start the device end with Samsung's signer
    /// block. `None` when the package has none of them. The block is not
    /// verified here: only the bootloader can do that. A vbmeta that turns the
    /// verification off was modified, even if it still has the block.
    pub signed: Option<bool>,
    /// What it says about the devices it was made for.
    pub origin: Origin,
    pub notices: Vec<Notice>,
}

impl Package {
    /// Reads the structure and metadata of a file, without verifying its digest.
    pub fn inspect(path: &Path) -> Result<Self, FirmwareError> {
        let mut file = File::open(path).map_err(FirmwareError::io(path))?;
        let meta = file.metadata().map_err(FirmwareError::io(path))?;
        if !meta.is_file() {
            return Err(FirmwareError::Unrecognized(path.to_owned()));
        }
        let format = Format::of(&read_at(&mut file, path, 0, HEAD_LEN)?);
        let images = match format {
            Format::Tar => list_tar(path)?,
            Format::Zip | Format::Unknown if !has_image_name(path) => {
                return Err(FirmwareError::Unrecognized(path.to_owned()));
            }
            _ => vec![single_image(path, meta.len(), format)],
        };
        let mut package = Self {
            path: path.to_owned(),
            len: meta.len(),
            modified: meta.modified().ok(),
            format,
            kind: Sourced::new(FirmwareKind::Unknown, Source::FileContent, Confidence::Low),
            images,
            integrity: Integrity::NotChecked,
            version: None,
            facts: BTreeMap::new(),
            pit: None,
            signed: None,
            origin: Origin::named(path),
            notices: Vec::new(),
        };
        package.identify_images()?;
        let ramdisk = package.recognize();
        package.classify();
        package.read_metadata(ramdisk);
        package.derive_from_version();
        Ok(package)
    }

    /// Inspects the file and verifies its digest.
    pub fn analyze(path: &Path, job: Job<'_>) -> Result<Self, FirmwareError> {
        let mut package = Self::inspect(path)?;
        package.integrity = match package.format {
            Format::Tar => footer::verify(path, job)?,
            _ => Integrity::NoChecksum,
        };
        Ok(package)
    }

    #[must_use]
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Images that may be written, in package order.
    pub fn flashable(&self) -> impl Iterator<Item = &Image> {
        self.images.iter().filter(|i| i.flashable)
    }

    /// Whether both have an image for the same partition, by the names.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        let names = |package: &Self| -> Vec<String> {
            let images = package.flashable();
            images
                .map(|image| classify::plain_name(&image.name).to_owned())
                .collect()
        };
        let theirs = names(other);
        names(self).iter().any(|name| theirs.contains(name))
    }

    /// Total size after decompression; `None` if any image does not record it.
    #[must_use]
    pub fn expanded_len(&self) -> Option<u64> {
        self.flashable().map(|i| i.image_len).sum()
    }

    /// Fails if the file was replaced or edited since it was analyzed.
    pub fn ensure_unchanged(&self) -> Result<(), FirmwareError> {
        let meta = std::fs::metadata(&self.path).map_err(FirmwareError::io(&self.path))?;
        if meta.len() == self.len && meta.modified().ok() == self.modified {
            Ok(())
        } else {
            Err(FirmwareError::Changed(self.path.clone()))
        }
    }

    /// Compares the package with the device. Stock firmware is made for one
    /// model number, and a custom image for every one of the same design.
    #[must_use]
    pub fn fit(&self, target: &Target) -> Fit {
        // A partition table is only looked at, never written.
        if self.kind.value == FirmwareKind::Pit {
            return Fit::Unknown;
        }
        let kind = self.kind.value;
        let custom =
            self.signed != Some(true) && (kind.is_single_partition() || kind.slot().is_none());
        self.origin.fit(target, custom)
    }

    pub fn fact(&self, fact: FirmwareFact) -> Option<&Sourced<String>> {
        self.facts.get(&fact)
    }

    fn set(
        &mut self,
        fact: FirmwareFact,
        value: impl Into<String>,
        source: Source,
        confidence: Confidence,
    ) {
        let value = value.into();
        let known = self
            .facts
            .get(&fact)
            .is_some_and(|k| k.confidence >= confidence);
        if !known && !value.trim().is_empty() {
            self.facts
                .insert(fact, Sourced::new(value, source, confidence));
        }
    }

    /// Looks at the first bytes of every image, through LZ4 when needed.
    fn identify_images(&mut self) -> Result<(), FirmwareError> {
        for index in 0..self.images.len() {
            let mut head = vec![0u8; HEAD_LEN];
            let image = &self.images[index];
            // Damaged data is reported later, by the integrity and dry-run
            // checks. Here it only means the content stays unknown.
            let read = ImageReader::open(&self.path, image)?
                .read_block(&mut head)
                .unwrap_or(0);
            let head = &head[..read];
            let content = Format::of(head);
            let promised = match content {
                Format::Boot | Format::VendorBoot => boot::promised_len(head),
                Format::Vbmeta => avb::promised_len(head),
                _ => None,
            };
            if let Some(found) = image.image_len {
                ensure_whole(&image.name, promised, found)?;
            }
            let is_pit = content == Format::Pit
                && classify::plain_name(&image.name)
                    .to_ascii_lowercase()
                    .ends_with(".pit");
            self.images[index].content = content;
            self.images[index].promised_len = promised;
            if is_pit || (content == Format::Pit && self.images.len() == 1) {
                self.pit = self.load_pit(index)?;
                // A PIT is read for reference. Rustodin does not repartition.
                self.images[index].flashable = false;
            }
        }
        Ok(())
    }

    fn load_pit(&self, index: usize) -> Result<Option<Pit>, FirmwareError> {
        let mut data = Vec::new();
        ImageReader::open(&self.path, &self.images[index])?
            .take(limits::MAX_PIT)
            .read_to_end(&mut data)
            .map_err(FirmwareError::io(&self.path))?;
        Ok(Some(Pit::parse(&data)?))
    }

    /// Gives a loose image the name of its partition when the contents tell
    /// which one it is, because people download `OrangeFox-r8q.img` and
    /// `vbmeta (1).img`. Without that name nothing would know where it goes.
    fn recognize(&mut self) -> Option<Ramdisk> {
        let file_name = self.file_name().to_ascii_lowercase();
        let [image] = self.images.as_mut_slice() else {
            return None;
        };
        if self.format == Format::Tar {
            return None;
        }
        let ramdisk = match image.content {
            Format::Boot | Format::VendorBoot
                if image.image_len.unwrap_or(limits::MAX_PROBE) <= limits::MAX_PROBE =>
            {
                ImageReader::open(&self.path, image)
                    .ok()
                    .and_then(Ramdisk::read)
            }
            _ => None,
        };
        let says = |words: &[&str]| words.iter().any(|word| file_name.contains(word));
        // Some devices start the recovery from the boot partition, so a name
        // that says `boot` is believed.
        let recovery = image.content == Format::Boot
            && !says(&["boot"])
            && (ramdisk.as_ref().is_some_and(|r| r.has_recovery)
                || says(&["recovery", "twrp", "orangefox"]));
        let partition = match image.content {
            Format::Vbmeta if says(&["vbmeta_system"]) => Some("vbmeta_system.img"),
            Format::Vbmeta if !says(&["vbmeta_vendor"]) => Some("vbmeta.img"),
            _ if recovery => Some("recovery.img"),
            _ => None,
        };
        if let Some(partition) = partition.filter(|p| classify::plain_name(&image.name) != *p) {
            partition.clone_into(&mut image.name);
        }
        ramdisk
    }

    fn classify(&mut self) {
        let file_name = self.file_name();
        if self.format == Format::Pit {
            self.kind = Sourced::new(FirmwareKind::Pit, Source::FileContent, Confidence::High);
            return;
        }
        let names: Vec<&str> = self
            .images
            .iter()
            .filter(|i| !i.name.contains('/'))
            .map(|i| i.name.as_str())
            .collect();
        self.kind = classify::classify(&file_name, &names);
        if self.format != Format::Tar && !self.kind.value.is_single_partition() {
            self.kind = Sourced::new(FirmwareKind::Image, Source::FileContent, Confidence::High);
        }
        if let Some(claimed) = classify::kind_from_file_name(&file_name) {
            let found = self.kind.value;
            if found.slot().is_some() && found.slot() != claimed.slot() {
                self.notices.push(Notice::NameDisagrees { claimed, found });
            }
        }
        if self.kind.value.slot() == Some(rustodin_core::Slot::Csc)
            && let Some(code) = classify::csc_code(&file_name)
        {
            self.set(FirmwareFact::Csc, code, Source::FileName, Confidence::Low);
        }
    }

    /// Reads AVB, boot header, signer and ramdisk metadata from the images
    /// likely to have it. Failures are ignored: missing metadata is shown as
    /// unavailable. `ramdisk` is the one of a loose image, already read.
    fn read_metadata(&mut self, mut ramdisk: Option<Ramdisk>) {
        const SOURCES: [&str; 6] = [
            "vbmeta.img",
            "boot.img",
            "init_boot.img",
            "recovery.img",
            "sboot.bin",
            "abl.elf",
        ];
        for wanted in SOURCES {
            let plain = |image: &Image| classify::plain_name(&image.name).to_owned();
            let Some(image) = self.images.iter().find(|i| plain(i) == wanted).cloned() else {
                continue;
            };
            if image.image_len.unwrap_or(limits::MAX_PROBE) > limits::MAX_PROBE {
                continue;
            }
            let Ok(probe) = Probe::read(&self.path, &image) else {
                continue;
            };
            // Verified Boot signs vbmeta in its own way, so the block may be
            // missing there. One unsigned image is enough to say no.
            if probe.signer.is_some() || wanted != "vbmeta.img" {
                self.signed = Some(probe.signer.is_some() && self.signed != Some(false));
            }
            let vbmeta = probe.vbmeta.as_deref().filter(|_| wanted == "vbmeta.img");
            if vbmeta.is_some_and(avb::turns_verification_off) {
                self.signed = Some(false);
            }
            self.apply_probe(&probe);
            let mut evidence = probe.evidence(wanted);
            // Samsung's own images say it in the signed metadata. The others
            // may have a borrowed fingerprint there, or nothing.
            let told = probe.signer.is_some() && evidence.codenames.iter().any(|c| is_known(c));
            if matches!(image.content, Format::Boot | Format::VendorBoot) && !told {
                let ramdisk = ramdisk.take().or_else(|| {
                    let reader = ImageReader::open(&self.path, &image).ok()?;
                    Ramdisk::read(reader)
                });
                let inside = ramdisk.map(|r| r.codenames()).unwrap_or_default();
                if inside.iter().any(|c| is_known(c)) {
                    evidence.models.clear();
                    evidence.codenames.clear();
                }
                if evidence.codenames.is_empty() {
                    evidence.codenames = inside;
                }
            }
            self.origin.learn(evidence);
        }
        if let Some(ramdisk) = ramdisk {
            // A loose image that is none of the above, such as `vendor_boot`.
            let place = self.file_name();
            self.origin.learn(Evidence {
                codenames: ramdisk.codenames(),
                ..Evidence::new(&place)
            });
        }
        self.read_table_name();
        if let Some(codename) = self.origin.codename().map(str::to_owned) {
            let (source, confidence) = (Source::FileContent, Confidence::Medium);
            self.set(FirmwareFact::Codename, codename, source, confidence);
        }
    }

    /// A stock CSC package holds a table named after the device, such as
    /// `R8Q_EUR_OPENX.pit`, and nothing else that says whose it is.
    fn read_table_name(&mut self) {
        if self.format != Format::Tar {
            return;
        }
        let names = self.images.iter().map(|i| classify::plain_name(&i.name));
        let tables = names.filter(|name| name.to_ascii_lowercase().ends_with(".pit"));
        let evidence: Vec<Evidence> = tables
            .filter_map(|name| {
                let codename = name.split(['_', '.']).next()?.to_ascii_lowercase();
                is_known(&codename).then(|| Evidence {
                    codenames: vec![codename],
                    ..Evidence::new(name)
                })
            })
            .collect();
        for evidence in evidence {
            self.origin.learn(evidence);
        }
    }

    fn apply_probe(&mut self, probe: &Probe) {
        if let Some(properties) = probe.vbmeta.as_deref().and_then(avb::properties) {
            self.apply_avb(&properties);
        }
        if let Some(info) = boot::BootInfo::parse(&probe.head) {
            if let Some(version) = info.os_version {
                let short = version.trim_end_matches(".0").to_owned();
                self.set(
                    FirmwareFact::AndroidVersion,
                    short,
                    Source::BootHeader,
                    Confidence::Medium,
                );
            }
            if let Some(patch) = info.patch_level {
                self.set(
                    FirmwareFact::SecurityPatch,
                    patch,
                    Source::BootHeader,
                    Confidence::Medium,
                );
            }
        }
        if let Some(info) = &probe.signer {
            self.offer_version(&info.version, Source::SignerBlock, Confidence::High);
            self.set(
                FirmwareFact::Model,
                info.model.clone(),
                Source::SignerBlock,
                Confidence::High,
            );
            self.set(
                FirmwareFact::BuildType,
                info.variant.clone(),
                Source::SignerBlock,
                Confidence::High,
            );
            if let Some(date) = info
                .build_time
                .get(..8)
                .filter(|d| d.bytes().all(|b| b.is_ascii_digit()))
            {
                let date = format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..8]);
                self.set(
                    FirmwareFact::BuildDate,
                    date,
                    Source::SignerBlock,
                    Confidence::High,
                );
            }
        }
    }

    fn apply_avb(&mut self, properties: &BTreeMap<String, String>) {
        let find = |suffix: &str| avb::property(properties, suffix);
        if let Some(version) = find("os_version") {
            self.set(
                FirmwareFact::AndroidVersion,
                version.clone(),
                Source::Avb,
                Confidence::High,
            );
        }
        if let Some(patch) = find("security_patch") {
            self.set(
                FirmwareFact::SecurityPatch,
                patch.clone(),
                Source::Avb,
                Confidence::High,
            );
        }
        if let Some(print) = avb::fingerprint(properties) {
            self.offer_version(&print.incremental, Source::Avb, Confidence::High);
            self.set(
                FirmwareFact::AndroidVersion,
                print.release,
                Source::Avb,
                Confidence::High,
            );
            self.set(
                FirmwareFact::BuildNumber,
                format!("{}.{}", print.build_id, print.incremental),
                Source::Avb,
                Confidence::High,
            );
            self.set(
                FirmwareFact::Codename,
                print.device,
                Source::Avb,
                Confidence::High,
            );
            self.set(
                FirmwareFact::BuildType,
                print.build_type,
                Source::Avb,
                Confidence::High,
            );
        }
    }

    fn offer_version(&mut self, text: &str, source: Source, confidence: Confidence) {
        let known = self
            .version
            .as_ref()
            .is_some_and(|v| v.confidence >= confidence);
        if let (false, Some(version)) = (known, FirmwareVersion::parse(text)) {
            self.version = Some(Sourced::new(version, source, confidence));
        }
    }

    /// Fills what follows from the version string, preferring one found inside
    /// the package over one in the file name.
    fn derive_from_version(&mut self) {
        if let Some(named) = FirmwareVersion::find_in(&self.file_name()) {
            // A CSC package holds no better source, so its name is all there is.
            self.offer_version(&named.raw, Source::FileName, Confidence::Low);
        }
        let Some(Sourced {
            value: version,
            source,
            confidence,
        }) = self.version.clone()
        else {
            if let Some(model) = model_in_old_version(&self.file_name()) {
                let (source, confidence) = (Source::FileName, Confidence::Low);
                self.set(FirmwareFact::Model, model.as_str(), source, confidence);
            }
            return;
        };
        // The layout of the string is a convention, hence never "high".
        let derived = confidence.min(Confidence::Medium);
        let source = if source == Source::FileName {
            source
        } else {
            Source::VersionString
        };
        self.set(FirmwareFact::Model, version.model.as_str(), source, derived);
        self.set(
            FirmwareFact::BootloaderRevision,
            version.bootloader.to_string(),
            source,
            derived,
        );
        self.set(
            FirmwareFact::BuildNumber,
            version.raw.clone(),
            source,
            derived,
        );
        if let Some(month) = version.build_month() {
            self.set(FirmwareFact::BuildDate, month, source, derived);
        }
        let fact = if self.kind.value.slot() == Some(rustodin_core::Slot::Csc) {
            FirmwareFact::Csc
        } else {
            FirmwareFact::Region
        };
        self.set(fact, version.region, source, derived);
    }
}

/// The parts of an image that may hold metadata.
#[derive(Debug, Default)]
struct Probe {
    head: Vec<u8>,
    vbmeta: Option<Vec<u8>>,
    signer: Option<SignerInfo>,
}

impl Probe {
    const TAIL: usize = 64 * 1024;

    /// The device that the metadata names.
    fn evidence(&self, place: &str) -> Evidence {
        let mut found = Evidence::new(place);
        let print = self
            .vbmeta
            .as_deref()
            .and_then(avb::properties)
            .and_then(|properties| avb::fingerprint(&properties));
        if let Some(print) = print {
            found
                .models
                .extend(FirmwareVersion::parse(&print.incremental).map(|v| v.model));
            found.codenames.push(print.device);
        }
        let model = self
            .signer
            .as_ref()
            .and_then(|signer| ModelNumber::parse(&signer.model));
        if let Some(model) = model.filter(|model| !found.models.contains(model)) {
            found.models.push(model);
        }
        found
    }

    fn read(path: &Path, image: &Image) -> Result<Self, FirmwareError> {
        let mut reader = ImageReader::open(path, image)?;
        let mut block = vec![0u8; limits::BLOCK];
        let (mut head, mut tail) = (Vec::new(), Vec::new());
        loop {
            let read = reader.read_block(&mut block)?;
            if head.is_empty() {
                head.extend(&block[..read.min(HEAD_LEN)]);
            }
            tail.extend(&block[..read]);
            let excess = tail.len().saturating_sub(Self::TAIL);
            tail.drain(..excess);
            if read < block.len() {
                break;
            }
            if reader.produced() > limits::MAX_PROBE {
                return Err(FirmwareError::Limit(format!(
                    "{} is too large to inspect",
                    image.name
                )));
            }
        }
        let mut signer = SignerInfo::find(&tail);
        let mut vbmeta = None;
        if head.starts_with(b"AVB0") {
            vbmeta = Self::section(path, image, 0, limits::MAX_VBMETA).ok();
        } else if let Some(footer) = avb::footer(&tail)
            .filter(|f| f.len <= limits::MAX_VBMETA && f.offset <= limits::MAX_PROBE)
        {
            // Such an image is filled up to the size of its partition, so its
            // own end, where the signer block may be, is before the metadata.
            let before = footer.offset.min(Self::TAIL as u64);
            let start = footer.offset - before;
            if let Ok(mut end) = Self::section(path, image, start, before + footer.len) {
                let metadata = end.split_off(end.len().min(before as usize));
                signer = signer.or_else(|| SignerInfo::find(&end));
                vbmeta = Some(metadata);
            }
        }
        Ok(Self {
            head,
            vbmeta,
            signer,
        })
    }

    /// Decodes again up to `offset`. Slower than seeking, but LZ4 cannot seek.
    fn section(
        path: &Path,
        image: &Image,
        offset: u64,
        len: u64,
    ) -> Result<Vec<u8>, FirmwareError> {
        let mut reader = ImageReader::open(path, image)?;
        std::io::copy(&mut (&mut reader).take(offset), &mut std::io::sink())
            .map_err(FirmwareError::io(path))?;
        let mut out = Vec::new();
        reader
            .take(len)
            .read_to_end(&mut out)
            .map_err(FirmwareError::io(path))?;
        Ok(out)
    }
}

/// A file cut by an interrupted download still begins like a good one, and a
/// loose image has no checksum. What its header promises is all there is to
/// compare with.
pub(crate) fn ensure_whole(
    image: &str,
    promised: Option<u64>,
    found: u64,
) -> Result<(), FirmwareError> {
    match promised {
        Some(expected) if found < expected => Err(FirmwareError::Short {
            image: image.to_owned(),
            expected,
            found,
        }),
        _ => Ok(()),
    }
}

fn single_image(path: &Path, len: u64, format: Format) -> Image {
    Image {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        offset: 0,
        stored_len: len,
        compression: if format == Format::Lz4 {
            Compression::Lz4
        } else {
            Compression::None
        },
        image_len: if format == Format::Lz4 {
            None
        } else {
            Some(len)
        },
        promised_len: None,
        content: format,
        flashable: true,
    }
    .with_lz4_len(path)
}

impl Image {
    fn with_lz4_len(mut self, path: &Path) -> Self {
        if self.compression == Compression::Lz4 {
            self.image_len = File::open(path)
                .ok()
                .and_then(|mut f| read_at(&mut f, path, self.offset, lz4::MAX_HEADER).ok())
                .and_then(|head| lz4::content_size(&head))
                .flatten();
        }
        self
    }
}

/// Raw images have no signature, so only the usual extensions are accepted.
fn has_image_name(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["img", "bin", "mbn", "elf", "ext4"].contains(&e.to_ascii_lowercase().as_str())
    })
}

fn list_tar(path: &Path) -> Result<Vec<Image>, FirmwareError> {
    let file = File::open(path).map_err(FirmwareError::io(path))?;
    let file_len = file.metadata().map_err(FirmwareError::io(path))?.len();
    let mut archive = tar::Archive::new(file);
    let mut images: Vec<Image> = Vec::new();
    let entries = archive
        .entries_with_seek()
        .map_err(|e| FirmwareError::archive(path, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| FirmwareError::archive(path, e))?;
        let kind = entry.header().entry_type();
        if kind.is_dir() || kind.is_pax_global_extensions() {
            continue;
        }
        let name = safe_name(&entry.path_bytes())?;
        if !kind.is_file() && !kind.is_contiguous() {
            // Links and devices have no place in firmware.
            return Err(FirmwareError::UnsafeName(name));
        }
        if images.len() == limits::MAX_ENTRIES {
            return Err(FirmwareError::Limit(format!(
                "more than {} files in the archive",
                limits::MAX_ENTRIES
            )));
        }
        if images.iter().any(|i| i.name == name) {
            return Err(FirmwareError::archive(
                path,
                format!("{name} appears twice"),
            ));
        }
        let (offset, stored_len) = (entry.raw_file_position(), entry.size());
        if offset
            .checked_add(stored_len)
            .is_none_or(|end| end > file_len)
        {
            return Err(FirmwareError::Short {
                image: name,
                expected: stored_len,
                found: file_len.saturating_sub(offset),
            });
        }
        images.push(Image {
            compression: Compression::None,
            image_len: Some(stored_len),
            promised_len: None,
            content: Format::Unknown,
            flashable: !name.contains('/'),
            name,
            offset,
            stored_len,
        });
    }
    if images.is_empty() {
        return Err(FirmwareError::archive(path, "the archive is empty"));
    }
    let mut file = File::open(path).map_err(FirmwareError::io(path))?;
    for image in &mut images {
        let head = read_at(
            &mut file,
            path,
            image.offset,
            lz4::MAX_HEADER.min(image.stored_len as usize),
        )?;
        if let Some(len) = lz4::content_size(&head) {
            if len.is_some_and(|l| l > limits::MAX_IMAGE) {
                return Err(FirmwareError::Limit(format!(
                    "{} claims {} bytes",
                    image.name,
                    len.unwrap_or(0)
                )));
            }
            image.compression = Compression::Lz4;
            image.image_len = len;
        }
    }
    Ok(images)
}

/// Accepts plain relative names only.
fn safe_name(raw: &[u8]) -> Result<String, FirmwareError> {
    let text = String::from_utf8_lossy(raw).into_owned();
    let name = text.strip_prefix("./").unwrap_or(&text);
    let unsafe_part = |p: &str| p.is_empty() || p == "." || p == "..";
    let bad = name.is_empty()
        || name.len() > 512
        || name.contains(['\\', ':', '\u{fffd}'])
        || name.chars().any(char::is_control)
        || name.split('/').any(unsafe_part);
    if bad {
        Err(FirmwareError::UnsafeName(text))
    } else {
        Ok(name.to_owned())
    }
}

fn read_at(
    file: &mut File,
    path: &Path,
    offset: u64,
    len: usize,
) -> Result<Vec<u8>, FirmwareError> {
    file.seek(SeekFrom::Start(offset))
        .map_err(FirmwareError::io(path))?;
    let mut out = Vec::with_capacity(len);
    file.take(len as u64)
        .read_to_end(&mut out)
        .map_err(FirmwareError::io(path))?;
    Ok(out)
}
