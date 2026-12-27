use std::collections::BTreeMap;
use std::fs::File;

use rustodin_core::Slot;
use rustodin_diagnostics::{Diagnosis, ErrorCode, Stage};
use rustodin_firmware::reader::check_open_image;
use rustodin_firmware::{FirmwareError, FirmwareSet, Image, ImageReader, Integrity, Job, Package};
use rustodin_pit::Pit;
use rustodin_protocol::Target;
use rustodin_validator::map_images;

/// One image, checked and with a confirmed destination.
#[derive(Debug, Clone)]
pub struct FlashItem {
    pub slot: Slot,
    pub image: Image,
    pub target: Target,
    /// Exact number of bytes the device will receive.
    pub len: u64,
}

/// Everything needed to flash. Holding it keeps the files open and locked.
#[derive(Debug)]
pub struct FlashPlan {
    pub items: Vec<FlashItem>,
    pub total: u64,
    files: BTreeMap<Slot, (Package, File)>,
}

impl FlashPlan {
    pub(crate) fn reader(&self, item: &FlashItem) -> Result<ImageReader, FirmwareError> {
        let (package, file) = self
            .files
            .get(&item.slot)
            .ok_or_else(|| FirmwareError::Limit(format!("no open file for {}", item.slot)))?;
        ImageReader::from_file(file, &package.path, &item.image)
    }

    pub(crate) fn ensure_unchanged(&self) -> Result<(), FirmwareError> {
        self.files
            .values()
            .try_for_each(|(package, _)| package.ensure_unchanged())
    }

    /// Slot and file name of each package.
    #[must_use]
    pub fn sources(&self) -> Vec<(String, String)> {
        self.files
            .iter()
            .map(|(slot, (package, _))| (slot.to_string(), package.file_name()))
            .collect()
    }
}

/// Opens, locks and fully checks every image. Nothing is sent to a device.
pub fn prepare(set: &FirmwareSet, pit: &Pit, job: Job<'_>) -> Result<FlashPlan, Diagnosis> {
    let fail = |error: &FirmwareError| Diagnosis::of(error, Stage::Preparation);
    let mapping = map_images(set, pit);
    if let Some((_, file)) = mapping.unmapped.first() {
        return Err(Diagnosis::new(
            ErrorCode::PitUnmapped,
            Stage::Preparation,
            file.clone(),
        ));
    }
    if let Some((file, len, capacity)) = mapping.too_large.first() {
        let text = format!("{file}: {len} > {capacity}");
        return Err(Diagnosis::new(
            ErrorCode::PitTooLarge,
            Stage::Preparation,
            text,
        ));
    }

    // LZ4 stores incompressible data as it is, so decoding alone would miss a
    // changed byte. Only the checksum of the package catches that.
    for (_, package) in set.packages() {
        let reason = match &package.integrity {
            Integrity::Verified { .. } | Integrity::NoChecksum => continue,
            Integrity::Mismatch { expected, actual } => format!("{expected} != {actual}"),
            Integrity::NotChecked => "the checksum was not verified".to_owned(),
        };
        return Err(
            Diagnosis::new(ErrorCode::FwChecksum, Stage::Preparation, reason)
                .with("context.file", package.file_name()),
        );
    }

    let mut files = BTreeMap::new();
    for (slot, package) in set.packages() {
        let file = open_locked(package).map_err(|e| fail(&e))?;
        files.insert(slot, (package.clone(), file));
    }
    let mut plan = FlashPlan {
        items: Vec::new(),
        total: 0,
        files,
    };
    plan.ensure_unchanged().map_err(|e| fail(&e))?;

    let expected = set.expanded_len().unwrap_or_else(|| set.total_len());
    for planned in &mapping.planned {
        let entry = pit
            .entries
            .iter()
            .find(|e| e.id == planned.partition_id && e.name == planned.partition);
        let image = set
            .slots
            .get(&planned.slot)
            .and_then(|p| p.flashable().find(|i| i.name == planned.file));
        let (Some(target), Some(image)) = (entry.and_then(Target::from_entry), image) else {
            return Err(Diagnosis::new(
                ErrorCode::PitUnmapped,
                Stage::Preparation,
                planned.file.clone(),
            ));
        };
        let mut item = FlashItem {
            slot: planned.slot,
            image: image.clone(),
            target,
            len: 0,
        };
        let done = plan.total;
        let report = |bytes: u64, _: u64| (job.reporter())(done + bytes, expected);
        let mut reader = plan.reader(&item).map_err(|e| fail(&e))?;
        item.len = check_open_image(&mut reader, image, Job::new(&report, job.cancel_flag()))
            .map_err(|e| fail(&e))?;
        if item.len == 0 {
            return Err(Diagnosis::new(
                ErrorCode::FwEmpty,
                Stage::Preparation,
                planned.file.clone(),
            ));
        }
        plan.total += item.len;
        plan.items.push(item);
    }
    if plan.items.is_empty() {
        return Err(Diagnosis::new(
            ErrorCode::FwEmpty,
            Stage::Preparation,
            "no images to flash",
        ));
    }
    Ok(plan)
}

/// A shared lock stops other programs from replacing the contents, where the
/// system enforces it. File systems without locks are accepted.
fn open_locked(package: &Package) -> Result<File, FirmwareError> {
    let io = |source| FirmwareError::Io {
        path: package.path.clone(),
        source,
    };
    let file = File::open(&package.path).map_err(io)?;
    match file.try_lock_shared() {
        Err(std::fs::TryLockError::WouldBlock) => Err(FirmwareError::Changed(package.path.clone())),
        Ok(()) | Err(std::fs::TryLockError::Error(_)) => Ok(file),
    }
}
