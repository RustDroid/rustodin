//! Loading and checking firmware files.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use rustodin_core::{AppState, Slot};
use rustodin_diagnostics::{Diagnosis, ErrorCode, Stage};
use rustodin_firmware::set::Placed;
use rustodin_firmware::{
    FirmwareError, FirmwareSet, Format, Integrity, Job, Package, scan, zipped,
};
use rustodin_logging::{Level, Module, RecordBuilder};
use rustodin_storage::LibraryEntry;
use rustodin_validator::Verdict;

use crate::{App, Event, ProgressUpdate};

impl App {
    /// Loads files and folders, putting each package in the slot its contents
    /// call for. Nothing starts by itself afterwards.
    ///
    /// Returns whether every path could be read. The others are kept either way.
    pub fn load(&mut self, paths: &[PathBuf]) -> bool {
        self.acknowledge();
        if !self.go(AppState::LoadingFirmware) {
            return false;
        }
        self.log.begin_operation();
        self.begin_cancellable();
        let mut set = (*self.firmware).clone();
        let mut failed = None;
        for path in paths {
            if let Err(error) = self.load_one(path, &mut set) {
                let stop = matches!(error, FirmwareError::Cancelled);
                self.problem(Diagnosis::of(&error, Stage::Loading));
                failed = Some(error);
                if stop {
                    break;
                }
            }
        }
        self.replace_firmware(set);
        self.log.end_operation();
        if self.firmware.is_empty() && failed.is_some() {
            self.go(AppState::Failed);
        }
        self.settle();
        failed.is_none()
    }

    fn load_one(&mut self, path: &Path, set: &mut FirmwareSet) -> Result<(), FirmwareError> {
        if path.is_dir() {
            let cancel = Arc::clone(&self.cancel);
            let files = scan::find(path, Job::new(&|_, _| {}, &cancel))?;
            self.log.write(
                self.info(Module::Firmware, "log.folder")
                    .arg("folder", path.display())
                    .arg("count", files.len()),
            );
            if files.is_empty() {
                return Err(FirmwareError::Unrecognized(path.to_owned()));
            }
            for file in files {
                self.load_one(&file, set)?;
            }
            return Ok(());
        }
        if is_zip(path) {
            let folder = path.with_extension("");
            self.log.write(
                self.info(Module::Firmware, "log.extracting")
                    .arg("file", path.display())
                    .arg("folder", folder.display()),
            );
            let files = self.reading(None, |job| zipped::extract(path, &folder, job))?;
            if files.is_empty() {
                return Err(FirmwareError::Unrecognized(path.to_owned()));
            }
            for file in files {
                self.load_one(&file, set)?;
            }
            return Ok(());
        }
        let package = Package::inspect(path)?;
        let (name, kind) = (package.file_name(), package.kind.value);
        self.remember(&package);
        let (level, key) = match set.place(package) {
            Placed::Slot(_) => (Level::Info, "log.placed"),
            Placed::Pit => (Level::Info, "log.pit_file"),
            Placed::Duplicate(_) => (Level::Warning, "log.duplicate"),
            Placed::Extra => (Level::Warning, "log.no_slot"),
        };
        self.log.write(
            RecordBuilder::new(level, Module::Firmware, key)
                .arg("file", name)
                .arg("kind", kind),
        );
        Ok(())
    }

    /// Loads one file into a slot chosen by the user. The compatibility report
    /// still says so when the contents belong elsewhere.
    pub fn assign(&mut self, slot: Slot, path: &Path) {
        self.acknowledge();
        if !self.go(AppState::LoadingFirmware) {
            return;
        }
        match Package::inspect(path) {
            Ok(package) => {
                self.log.write(
                    self.info(Module::Firmware, "log.placed")
                        .arg("file", package.file_name())
                        .arg("kind", package.kind.value),
                );
                self.remember(&package);
                let mut set = (*self.firmware).clone();
                set.assign(slot, package);
                self.replace_firmware(set);
            }
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Loading)),
        }
        self.settle();
    }

    pub fn clear_slot(&mut self, slot: Slot) {
        if self.state().is_busy() {
            return;
        }
        let mut set = (*self.firmware).clone();
        set.clear_slot(slot);
        self.replace_firmware(set);
        self.settle();
    }

    /// Swaps a slot with one of the files that wanted the same place.
    pub fn use_alternative(&mut self, slot: Slot, path: &Path) {
        let mut set = (*self.firmware).clone();
        let Some(index) = set
            .duplicates
            .iter()
            .position(|(s, p)| *s == slot && p.path == path)
        else {
            return;
        };
        if self.state().is_busy() {
            return;
        }
        let (_, chosen) = set.duplicates.swap_remove(index);
        if let Some(current) = set.slots.insert(slot, chosen) {
            set.duplicates.push((slot, current));
        }
        self.replace_firmware(set);
        self.settle();
    }

    /// Clears the selection and the last result, like Odin's Reset.
    pub fn reset(&mut self) {
        if self.state().is_busy() {
            return;
        }
        self.firmware = Arc::default();
        self.report = None;
        self.rehearsed = false;
        self.settle();
    }

    pub(crate) fn replace_firmware(&mut self, set: FirmwareSet) {
        self.firmware = Arc::new(set);
        self.rehearsed = false;
        self.reevaluate();
    }

    fn remember(&mut self, package: &Package) {
        self.library.remember(LibraryEntry::of(package));
        self.save_library();
    }

    fn save_library(&mut self) {
        if let Err(error) = self.storage.save_library(&self.library) {
            self.problem(Diagnosis::of(&error, Stage::Settings));
        }
    }

    /// Adds every firmware file under a folder to the library, without selecting
    /// any of them.
    pub fn scan_into_library(&mut self, folder: &Path) {
        if !self.go(AppState::LoadingFirmware) {
            return;
        }
        self.begin_cancellable();
        match self.reading(None, |job| scan::find(folder, job)) {
            Ok(files) => {
                self.log.write(
                    self.info(Module::Firmware, "log.folder")
                        .arg("folder", folder.display())
                        .arg("count", files.len()),
                );
                for file in files {
                    // ZIPs are left out: they are only opened when loaded.
                    if let Ok(package) = Package::inspect(&file) {
                        self.library.remember(LibraryEntry::of(&package));
                    }
                }
                self.save_library();
            }
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Loading)),
        }
        self.settle();
    }

    /// Writes the firmware set of the simulator to the data folder and loads it.
    pub fn load_samples(&mut self, corrupt: bool) {
        let folder = self.storage.paths().samples();
        match rustodin_simulator::write_samples(&folder, corrupt) {
            Ok(samples) => {
                let paths: Vec<PathBuf> = samples
                    .default_choice()
                    .iter()
                    .map(|p| p.to_path_buf())
                    .collect();
                self.reset();
                self.load(&paths);
            }
            Err(error) => {
                self.problem(Diagnosis::new(
                    ErrorCode::IoWrite,
                    Stage::Loading,
                    error.to_string(),
                ));
            }
        }
    }

    pub fn toggle_favorite(&mut self, path: &Path) {
        self.library.toggle_favorite(path);
        self.save_library();
        self.publish();
    }

    /// Removes a file from the library. The file itself stays where it is.
    pub fn forget(&mut self, path: &Path) {
        self.library.forget(path);
        self.save_library();
        self.publish();
    }

    /// Like [`App::analyze`], but first reads the partition table when a device
    /// in Download Mode is connected. That only reads, and without the table the
    /// verdict could never be positive.
    pub fn analyze_with_device(&mut self) -> Option<Verdict> {
        let reachable = self
            .device
            .as_ref()
            .is_some_and(|d| d.mode == rustodin_core::ConnectionMode::Download);
        if reachable && self.device_pit.is_none() && !self.firmware.is_empty() {
            self.acknowledge();
            self.read_pit();
        }
        self.analyze()
    }

    /// Verifies checksums and evaluates compatibility.
    pub fn analyze(&mut self) -> Option<Verdict> {
        self.acknowledge();
        if self.firmware.is_empty() || !self.go(AppState::Validating) {
            return None;
        }
        self.log.begin_operation();
        self.begin_cancellable();
        let result = self.verify_checksums();
        self.log.end_operation();
        match result {
            Ok(()) => {}
            Err(error @ FirmwareError::Cancelled) => {
                self.problem(Diagnosis::of(&error, Stage::Integrity));
                self.settle();
                return None;
            }
            Err(error) => {
                self.coded_failure(&error, Stage::Integrity);
                return None;
            }
        }
        self.reevaluate();
        let report = self.report.clone()?;
        let level = match report.verdict {
            Verdict::Compatible => Level::Success,
            Verdict::Attention | Verdict::NotVerified => Level::Warning,
            Verdict::Incompatible => Level::Error,
        };
        let lang = self.settings.lang();
        self.log.write(
            RecordBuilder::new(level, Module::Validator, "log.verdict")
                .stage(Stage::Compatibility)
                .arg("verdict", lang.t(report.verdict.key())),
        );
        for check in report.reasons() {
            let mut entry = RecordBuilder::new(Level::Debug, Module::Validator, "log.check")
                .arg("check", check.title(lang))
                .arg("text", check.explanation(lang));
            if let Some(code) = check.code {
                entry = entry.code(code);
            }
            self.log.write(entry);
        }
        self.settle();
        Some(report.verdict)
    }

    fn verify_checksums(&mut self) -> Result<(), FirmwareError> {
        let mut set = (*self.firmware).clone();
        let count = set.slots.len();
        for (index, (slot, package)) in set.slots.iter_mut().enumerate() {
            let name = package.file_name();
            package.ensure_unchanged()?;
            if package.format == Format::Tar {
                self.log.write(
                    self.info(Module::Firmware, "log.verifying")
                        .arg("file", &name),
                );
                let path = package.path.clone();
                package.integrity = self.reading(Some((name.clone(), index, count)), |job| {
                    rustodin_firmware::footer::verify(&path, job)
                })?;
            } else {
                package.integrity = Integrity::NoChecksum;
            }
            match &package.integrity {
                Integrity::Mismatch { expected, actual } => {
                    self.problem(
                        Diagnosis::new(
                            ErrorCode::FwChecksum,
                            Stage::Integrity,
                            format!("{expected} != {actual}"),
                        )
                        .with("context.file", name),
                    );
                }
                Integrity::Verified { md5 } => self.log.write(
                    RecordBuilder::new(Level::Success, Module::Firmware, "log.verified")
                        .arg("slot", slot)
                        .details(format!("MD5 {md5}")),
                ),
                _ => {}
            }
        }
        for package in set.slots.values() {
            self.library.remember(LibraryEntry::of(package));
        }
        self.save_library();
        self.firmware = Arc::new(set);
        Ok(())
    }

    /// Runs a long read, turning its progress into events.
    pub(crate) fn reading<T, E>(
        &mut self,
        item: Option<(String, usize, usize)>,
        work: impl FnOnce(Job<'_>) -> Result<T, E> + Send,
    ) -> Result<T, E>
    where
        T: Send,
        E: Send,
    {
        let (done, total) = (AtomicU64::new(0), AtomicU64::new(0));
        let cancel = Arc::clone(&self.cancel);
        let start = Instant::now();
        std::thread::scope(|scope| {
            let (send, receive) = mpsc::channel();
            let worker = scope.spawn(|| {
                let report = |d: u64, t: u64| {
                    done.store(d, Ordering::Relaxed);
                    total.store(t, Ordering::Relaxed);
                };
                let send = send;
                // The receiver outlives this thread, so sending cannot fail.
                let _ = send.send(work(Job::new(&report, &cancel)));
            });
            loop {
                match receive.recv_timeout(Duration::from_millis(60)) {
                    Ok(result) => return result,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => match worker.join() {
                        Err(panic) => std::panic::resume_unwind(panic),
                        Ok(()) => unreachable!("the worker always sends its result"),
                    },
                }
                let (name, position) = match &item {
                    Some((name, index, count)) => (Some(name.clone()), Some((*index, *count))),
                    None => (None, None),
                };
                self.emit(Event::Progress(ProgressUpdate {
                    done: done.load(Ordering::Relaxed),
                    total: total.load(Ordering::Relaxed),
                    elapsed: start.elapsed(),
                    item: name,
                    position,
                    ..ProgressUpdate::default()
                }));
            }
        })
    }
}

fn is_zip(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && Format::of(&head) == Format::Zip
}
