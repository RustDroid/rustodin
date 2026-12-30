//! ADB sideload, from the chosen file to the logs of the recovery.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use rustodin_adb::{
    AdbDevice, AdbError, AdbState, InstallLog, RebootTarget, SideloadEnd, Sideloaded, installed,
};
use rustodin_core::{AppState, ConnectionMode, format};
use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode, Stage};
use rustodin_firmware::{Fit, OtaPackage};
use rustodin_flash::RateMeter;
use rustodin_logging::{Level, Module, RecordBuilder};
use rustodin_storage::Operation;

use crate::device::Presence;
use crate::{
    App, Event, Found, OperationReport, ProgressUpdate, Snapshot, StepOutcome, StepReport, scan_usb,
};

/// Time for the restart and for the user to choose the option on the device.
const ENTER: Duration = Duration::from_secs(5 * 60);
/// Time for the recovery to be back after the installation.
const RETURN: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(500);
/// A device that is on the USB bus for this long and not in ADB needs help.
const HIDDEN: Duration = Duration::from_secs(20);

/// Why a sideload cannot start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideloadBlocker {
    Busy,
    Simulator,
    /// ADB does not exist in Download Mode.
    DownloadMode,
    NoDevice,
    NoDebugging,
    /// The device offers ADB, and no ADB server runs on this computer.
    NoAdb,
    /// The ADB server runs and does not list the device.
    AdbHidden,
    Unauthorized,
    OtherMode,
    NoPackage,
    /// The package says that it is for other devices.
    OtherDevice,
}

impl SideloadBlocker {
    pub const ALL: [Self; 11] = [
        Self::Busy,
        Self::Simulator,
        Self::DownloadMode,
        Self::NoDevice,
        Self::NoDebugging,
        Self::NoAdb,
        Self::AdbHidden,
        Self::Unauthorized,
        Self::OtherMode,
        Self::NoPackage,
        Self::OtherDevice,
    ];

    /// Translation key of the reason.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Busy => "sideload.why.busy",
            Self::Simulator => "sideload.why.simulator",
            Self::DownloadMode => "sideload.why.download_mode",
            Self::NoDevice => "sideload.why.no_device",
            Self::NoDebugging => "sideload.why.no_debugging",
            Self::NoAdb => "sideload.why.no_adb",
            Self::AdbHidden => "sideload.why.adb_hidden",
            Self::Unauthorized => "sideload.why.unauthorized",
            Self::OtherMode => "sideload.why.other_mode",
            Self::NoPackage => "sideload.why.no_package",
            Self::OtherDevice => "sideload.why.other_device",
        }
    }

    const fn code(self) -> ErrorCode {
        match self {
            Self::Busy => ErrorCode::SysState,
            Self::NoDevice => ErrorCode::UsbNotFound,
            Self::NoAdb => ErrorCode::AdbServer,
            Self::AdbHidden => ErrorCode::AdbHidden,
            Self::Unauthorized => ErrorCode::AdbUnauthorized,
            Self::NoPackage => ErrorCode::FwNotPackage,
            Self::OtherDevice => ErrorCode::FwOtherDevice,
            Self::Simulator | Self::DownloadMode | Self::NoDebugging | Self::OtherMode => {
                ErrorCode::SideloadMode
            }
        }
    }
}

impl Snapshot {
    /// Why the connected device cannot receive any package now.
    #[must_use]
    pub fn sideload_access(&self) -> Option<SideloadBlocker> {
        if self.state.is_busy() {
            return Some(SideloadBlocker::Busy);
        }
        if self.simulator.is_some() {
            return Some(SideloadBlocker::Simulator);
        }
        match self.device.as_ref().map(|d| d.mode).unwrap_or_default() {
            ConnectionMode::AndroidAdb | ConnectionMode::Recovery | ConnectionMode::Sideload => {
                None
            }
            ConnectionMode::Download => Some(SideloadBlocker::DownloadMode),
            ConnectionMode::Disconnected => Some(SideloadBlocker::NoDevice),
            ConnectionMode::AndroidUsb => Some(SideloadBlocker::NoDebugging),
            ConnectionMode::AdbWaiting if self.adb_answers => Some(SideloadBlocker::AdbHidden),
            ConnectionMode::AdbWaiting => Some(SideloadBlocker::NoAdb),
            ConnectionMode::AdbUnauthorized => Some(SideloadBlocker::Unauthorized),
            ConnectionMode::Other => Some(SideloadBlocker::OtherMode),
        }
    }

    /// Why the chosen package cannot be sent now.
    #[must_use]
    pub fn sideload_blocker(&self) -> Option<SideloadBlocker> {
        self.sideload_access().or(match self.sideload_fit() {
            None => Some(SideloadBlocker::NoPackage),
            Some(Fit::OtherDevice) => Some(SideloadBlocker::OtherDevice),
            Some(_) => None,
        })
    }

    /// How the chosen package relates to the device.
    #[must_use]
    pub fn sideload_fit(&self) -> Option<Fit> {
        Some(self.sideload.as_ref()?.fit(self.target().as_ref()))
    }
}

/// What is left to say after a package was sent.
struct Sent {
    bytes: u64,
    /// What the log of the recovery says, if it says anything.
    installed: Option<bool>,
    logs: Option<PathBuf>,
    steps: Vec<StepReport>,
}

impl App {
    /// Looks at a package. Nothing is sent before the user confirms, and one
    /// that says it is for another device is not even kept.
    ///
    /// Returns why it was not accepted.
    pub fn choose_sideload(&mut self, path: &Path) -> Option<ErrorCode> {
        if self.state().is_busy() {
            return None;
        }
        self.acknowledge();
        let mut refused = None;
        match OtaPackage::read(path) {
            Ok(package) if package.fit(self.target().as_ref()) == Fit::OtherDevice => {
                self.sideload = None;
                refused = Some(ErrorCode::FwOtherDevice);
                self.refuse(&[(package.file_name(), &package.origin)]);
            }
            Ok(package) => {
                self.log.write(
                    self.info(Module::Adb, "log.sideload_chosen")
                        .arg("file", package.file_name())
                        .arg("size", format::bytes(package.len)),
                );
                self.sideload = Some(Arc::new(package));
            }
            Err(error) => {
                self.sideload = None;
                let diagnosis = Diagnosis::of(&error, Stage::Loading);
                refused = Some(diagnosis.code);
                self.problem(diagnosis);
            }
        }
        self.publish();
        refused
    }

    pub fn clear_sideload(&mut self) {
        if !self.state().is_busy() {
            self.sideload = None;
            self.publish();
        }
    }

    /// Sends the chosen package to the recovery.
    ///
    /// `confirmed` means that the user saw the file and the device and said
    /// yes to this very installation. Everything after that is automatic.
    pub fn sideload(&mut self, confirmed: bool) -> Option<OperationReport> {
        self.acknowledge();
        if let Some(blocker) = self.snapshot().sideload_blocker() {
            let why = self.settings.lang().t(blocker.key());
            self.problem(Diagnosis::new(blocker.code(), Stage::Preparation, why));
            return None;
        }
        if !confirmed {
            self.problem(Diagnosis::new(
                ErrorCode::SecNotAuthorized,
                Stage::Preparation,
                "the installation was not confirmed",
            ));
            return None;
        }
        let package = self.sideload.clone()?;
        let Presence::Adb(device, _) = self.presence.clone() else {
            return None;
        };
        if !self.go(AppState::Waiting) {
            return None;
        }
        let start = Instant::now();
        let operation = self.log.begin_operation();
        self.begin_cancellable();
        let _awake = self.stay_awake();
        self.expecting_restart = true;
        let mut read = 0;
        let result = self.sideload_steps(&package, &device, operation, &mut read);
        self.device_lock = None;
        self.log.end_operation();
        // Where the device is now, only the next look at it can tell.
        self.presence = Presence::Nothing;

        if result
            .as_ref()
            .is_err_and(|d| d.code == ErrorCode::SysCancelled)
        {
            // The device is somewhere between two modes. The next look tells.
            self.device = None;
            self.log
                .write(self.info(Module::Adb, "log.sideload_cancelled"));
            self.reevaluate();
            self.settle();
            return None;
        }
        let (sent, problem) = match result {
            Ok(sent) if sent.installed == Some(false) => {
                let problem = Diagnosis::new(
                    ErrorCode::SideloadFailed,
                    Stage::Finish,
                    "the log of the recovery reports a failure",
                )
                .on_device(writing(&package));
                (Some(sent), Some(problem))
            }
            Ok(sent) => (Some(sent), None),
            Err(diagnosis) => (None, Some(*diagnosis)),
        };
        let state = match &problem {
            None => AppState::Completed,
            Some(_) if self.state() == AppState::Flashing => AppState::RecoveryRequired,
            Some(_) if self.state() == AppState::Verifying => AppState::RecoveryRequired,
            Some(_) => AppState::Failed,
        };
        let report = OperationReport {
            operation: Operation::Sideload,
            success: problem.is_none(),
            confirmed: sent.as_ref().is_some_and(|s| s.installed.is_some()),
            steps: sent.as_ref().map(|s| s.steps.clone()).unwrap_or_default(),
            partitions: Vec::new(),
            // A recovery may read the package more than once.
            bytes: sent.as_ref().map_or(read.min(package.len), |s| s.bytes),
            elapsed: start.elapsed(),
            problem: problem.clone(),
            logs: sent.and_then(|s| s.logs),
        };
        if let Some(diagnosis) = problem {
            self.problem(diagnosis);
        }
        self.go(state);
        self.finish(&report);
        self.device = None;
        self.publish();
        Some(report)
    }

    fn sideload_steps(
        &mut self,
        package: &OtaPackage,
        device: &AdbDevice,
        operation: u64,
        read: &mut u64,
    ) -> Result<Sent, Box<Diagnosis>> {
        let unreadable = |e: std::io::Error| {
            Box::new(Diagnosis::new(
                ErrorCode::IoRead,
                Stage::Preparation,
                e.to_string(),
            ))
        };
        let mut file = File::open(&package.path).map_err(unreadable)?;
        if file.metadata().map_err(unreadable)?.len() != package.len {
            return Err(Box::new(Diagnosis::new(
                ErrorCode::IoChanged,
                Stage::Preparation,
                "the package is not the one that was chosen",
            )));
        }
        let Some(lock) = self.storage.lock_device() else {
            return Err(Box::new(Diagnosis::new(
                ErrorCode::DrvBusy,
                Stage::Connection,
                "another Rustodin process is using the device",
            )));
        };
        self.device_lock = Some(lock);

        // Tells this installation apart from earlier ones in the same log.
        let before = if device.state == AdbState::Recovery {
            self.recovery_log(&device.serial)
        } else {
            String::new()
        };
        let device = self.enter_sideload(device)?;
        self.go(AppState::Preparing);
        self.log.write(
            self.info(Module::Adb, "log.sideload_start")
                .stage(Stage::Transfer)
                .arg("file", package.file_name())
                .arg("size", format::bytes(package.len)),
        );
        let sent = self.send_package(package, &device, &mut file, read)?;
        self.go(AppState::Verifying);
        self.log.write(
            self.info(Module::Adb, "log.sideload_done")
                .stage(Stage::Finish)
                .arg("size", format::bytes(sent.sent))
                .details(format!("{:?}", sent.end)),
        );

        let mut steps = vec![
            StepReport::new("step.sideload_sent", StepOutcome::Passed)
                .arg("size", format::bytes(package.len)),
        ];
        let logs = self.logs_after(&device.serial);
        let result = logs
            .iter()
            .flatten()
            .find(|log| log.name == "recovery.log")
            .and_then(|log| installed(&log.text, &before));
        steps.push(match result {
            Some(true) => StepReport::new("step.sideload_installed", StepOutcome::Passed),
            Some(false) => StepReport::new("step.sideload_refused", StepOutcome::Failed),
            None => StepReport::new("step.sideload_unknown", StepOutcome::Attention),
        });
        let folder = if self.settings.install_logs {
            let found = logs.as_ref().is_some_and(|logs| !logs.is_empty());
            steps.push(if found {
                StepReport::new("step.logs_saved", StepOutcome::Passed)
            } else {
                StepReport::new("step.logs_unavailable", StepOutcome::Attention)
            });
            self.keep_logs(&logs.unwrap_or_default(), Some(operation))
        } else {
            None
        };
        Ok(Sent {
            bytes: package.len,
            installed: result,
            logs: folder,
            steps,
        })
    }

    /// Brings the device to the sideload, however it is running now.
    fn enter_sideload(&mut self, device: &AdbDevice) -> Result<AdbDevice, Box<Diagnosis>> {
        let adb = self.adb;
        if device.state == AdbState::Sideload {
            return Ok(device.clone());
        }
        let in_twrp = |serial: &str| adb.open_twrp_sideload(serial).unwrap_or(false);
        let mut asked_twrp = device.state == AdbState::Recovery && in_twrp(&device.serial);
        if asked_twrp {
            self.log.write(self.info(Module::Adb, "log.sideload_twrp"));
        } else {
            let target = match adb.reboot(&device.serial, RebootTarget::Sideload) {
                Ok(()) => RebootTarget::Sideload,
                // Until Android 9 only a rooted system can do that. The menu of
                // the recovery is the way that always exists.
                Err(AdbError::Refused(why)) if device.state != AdbState::Recovery => {
                    self.log.write(
                        RecordBuilder::new(Level::Debug, Module::Adb, "log.sideload_by_hand")
                            .details(why),
                    );
                    adb.reboot(&device.serial, RebootTarget::Recovery)
                        .map_err(|e| Box::new(Diagnosis::of(&e, Stage::Preparation)))?;
                    RebootTarget::Recovery
                }
                // Already in the menu, where the user has to choose.
                Err(AdbError::Refused(_)) => RebootTarget::Recovery,
                Err(error) => {
                    return Err(Box::new(Diagnosis::of(&error, Stage::Preparation)));
                }
            };
            self.log.write(
                self.info(Module::Adb, "log.reboot")
                    .arg("target", format!("{target:?}")),
            );
        }

        self.log.write(
            self.info(Module::Adb, "log.sideload_wait")
                .stage(Stage::Preparation),
        );
        let deadline = Instant::now() + ENTER;
        let mut left = device.state == AdbState::Recovery;
        let mut hidden: Option<Instant> = None;
        while Instant::now() < deadline {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(Box::new(Diagnosis::new(
                    ErrorCode::SysCancelled,
                    Stage::Preparation,
                    "cancelled while waiting for the sideload",
                )));
            }
            thread::sleep(POLL);
            let Ok(list) = adb.devices() else { continue };
            let listed = same_device(&list, device);
            if listed.is_some() || !offers_adb(&scan_usb()) {
                hidden = None;
            } else if hidden.get_or_insert_with(Instant::now).elapsed() > HIDDEN {
                return Err(late(
                    ErrorCode::AdbHidden,
                    "the USB bus shows an ADB device that the server does not list",
                ));
            }
            match listed {
                Some(found) if found.state == AdbState::Sideload => return Ok(found.clone()),
                // The restart ended in the menu of TWRP, which does not know
                // the request of Android.
                Some(found) if found.state == AdbState::Recovery && !left && !asked_twrp => {
                    asked_twrp = true;
                    if in_twrp(&found.serial) {
                        self.log.write(self.info(Module::Adb, "log.sideload_twrp"));
                    }
                }
                Some(_) => {}
                None => left = false,
            }
        }
        Err(late(
            ErrorCode::SideloadWait,
            "the device did not enter the sideload in time",
        ))
    }

    fn send_package(
        &mut self,
        package: &OtaPackage,
        device: &AdbDevice,
        file: &mut File,
        read: &mut u64,
    ) -> Result<Sideloaded, Box<Diagnosis>> {
        let adb = self.adb;
        let start = Instant::now();
        let mut meter = RateMeter::default();
        let mut last = Duration::ZERO;
        let mut update = ProgressUpdate {
            // Most recoveries read the package once to verify it and once to
            // install it, plus a little. `adb` uses the same proportion.
            total: package.len.saturating_mul(100) / 47,
            item: Some(package.file_name()),
            approximate: true,
            ..ProgressUpdate::default()
        };
        let result = adb.sideload(&device.serial, file, package.len, &mut |sent| {
            if sent > 0 {
                self.go(AppState::Flashing);
            }
            *read = sent;
            let elapsed = start.elapsed();
            if elapsed.saturating_sub(last) >= Duration::from_millis(100) {
                last = elapsed;
                meter.update(elapsed, sent);
                update.done = sent;
                update.elapsed = elapsed;
                update.bytes_per_second = meter.bytes_per_second();
                update.samples = Arc::new(meter.samples().to_vec());
                self.emit(Event::Progress(update.clone()));
            }
        });
        let started = self.state() == AppState::Flashing;
        let condition = || {
            if started {
                writing(package)
            } else {
                DeviceCondition::NotContacted
            }
        };
        let failed = |code, text: &str| {
            Box::new(Diagnosis::new(code, Stage::Transfer, text).on_device(condition()))
        };
        match result {
            // Everything was read at least once. The recovery may just have
            // left without a word, and its log or its screen tells the rest.
            Ok(sent) if sent.end == SideloadEnd::Closed && sent.sent < package.len => {
                let code = if started {
                    ErrorCode::SideloadFailed
                } else {
                    ErrorCode::SideloadWait
                };
                Err(failed(code, "the connection ended before the package"))
            }
            Ok(sent) if sent.end == SideloadEnd::Failed => {
                Err(failed(ErrorCode::SideloadFailed, "FAILFAIL"))
            }
            // Nothing was asked for, so nothing was installed.
            Ok(sent) if sent.sent == 0 => Err(failed(
                ErrorCode::SideloadFailed,
                "the recovery did not ask for the package",
            )),
            Ok(sent) => Ok(sent),
            Err(error) if started => Err(failed(ErrorCode::SideloadFailed, &error.to_string())),
            Err(error) => Err(Box::new(Diagnosis::of(&error, Stage::Transfer))),
        }
    }

    fn recovery_log(&self, serial: &str) -> String {
        self.adb
            .install_logs(serial)
            .ok()
            .into_iter()
            .flatten()
            .find(|log| log.name == "recovery.log")
            .map(|log| log.text)
            .unwrap_or_default()
    }

    /// Waits for the recovery to answer again. `None` if it does not.
    fn logs_after(&self, serial: &str) -> Option<Vec<InstallLog>> {
        let deadline = Instant::now() + RETURN;
        while Instant::now() < deadline {
            let ready = self.adb.devices().is_ok_and(|list| {
                list.iter()
                    .any(|d| d.serial == serial && d.state == AdbState::Recovery)
            });
            if ready {
                match self.adb.install_logs(serial) {
                    Ok(logs) => return Some(logs),
                    // It has no shell.
                    Err(AdbError::Refused(_) | AdbError::Unauthorized) => return None,
                    Err(_) => {}
                }
            }
            thread::sleep(POLL);
        }
        None
    }

    /// Copies the logs of the recovery that is running now.
    pub fn pull_install_logs(&mut self) {
        let Presence::Adb(device, _) = self.presence.clone() else {
            self.problem(Diagnosis::new(
                ErrorCode::SideloadMode,
                Stage::Tools,
                "no recovery is connected",
            ));
            return;
        };
        match self.adb.install_logs(&device.serial) {
            Ok(logs) if !logs.is_empty() => {
                self.keep_logs(&logs, None);
                self.publish();
            }
            Ok(_) => self.problem(Diagnosis::new(
                ErrorCode::AdbCommand,
                Stage::Tools,
                "the recovery has no installation logs",
            )),
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Tools)),
        }
    }

    /// Writes the logs to a folder of their own, without what identifies the
    /// device or the user. With an operation, its own log goes along.
    fn keep_logs(&mut self, logs: &[InstallLog], operation: Option<u64>) -> Option<PathBuf> {
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let folder = self.storage.paths().logs().join(format!("install_{stamp}"));
        let sanitizer = self.log.sanitizer();
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&folder)?;
            for log in logs {
                fs::write(folder.join(log.name), sanitizer.clean(&log.text))?;
            }
            if let Some(operation) = operation {
                let records = self.log.view().records;
                let own: Vec<_> = records.into_iter().filter(|r| r.op == operation).collect();
                let lang = self.settings.lang();
                rustodin_logging::export_text(&own, lang, true, &folder.join("rustodin.txt"))?;
            }
            Ok(())
        };
        match write() {
            Ok(()) => {
                self.log.write(
                    RecordBuilder::new(Level::Success, Module::Storage, "log.install_logs")
                        .arg("folder", folder.display()),
                );
                self.last_install_logs = Some(folder.clone());
                Some(folder)
            }
            Err(error) => {
                self.problem(Diagnosis::new(
                    ErrorCode::IoWrite,
                    Stage::Tools,
                    error.to_string(),
                ));
                None
            }
        }
    }
}

fn writing(package: &OtaPackage) -> DeviceCondition {
    DeviceCondition::WriteStarted {
        completed: Vec::new(),
        current: Some(package.file_name()),
    }
}

/// The device was asked for the sideload and did not get there.
fn late(code: ErrorCode, why: &str) -> Box<Diagnosis> {
    Box::new(
        Diagnosis::new(code, Stage::Preparation, why).on_device(DeviceCondition::OnlyRestarted),
    )
}

/// Whether a Samsung device offers ADB on the USB bus.
fn offers_adb(found: &Found) -> bool {
    found.usb.iter().any(|usb| usb.adb == Some(true))
}

/// The device after a restart. Its serial number is the same, except in a few
/// recoveries, where the names have to do.
fn same_device<'a>(list: &'a [AdbDevice], wanted: &AdbDevice) -> Option<&'a AdbDevice> {
    list.iter()
        .find(|d| d.serial == wanted.serial)
        .or_else(|| match list {
            [only] => {
                let named = wanted.codename.is_some() && only.codename == wanted.codename;
                (named && only.state == AdbState::Sideload).then_some(only)
            }
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustodin_core::Lang;

    #[test]
    fn every_reason_is_translated() {
        for lang in Lang::ALL {
            for blocker in SideloadBlocker::ALL {
                assert_ne!(lang.t(blocker.key()), blocker.key());
            }
        }
    }

    #[test]
    fn another_device_is_never_taken_for_the_same() {
        let device = |serial: &str, codename: &str, state| AdbDevice {
            codename: Some(codename.into()),
            ..AdbDevice::new(serial, state)
        };
        let wanted = device("A", "r8q", AdbState::Device);
        let other = [device("B", "a72q", AdbState::Sideload)];
        assert_eq!(same_device(&other, &wanted), None);
        let renamed = [device("0123456789", "r8q", AdbState::Sideload)];
        assert!(same_device(&renamed, &wanted).is_some());
        let two = [renamed[0].clone(), other[0].clone()];
        assert_eq!(same_device(&two, &wanted), None);
        let same = [other[0].clone(), device("A", "r8q", AdbState::Recovery)];
        assert_eq!(same_device(&same, &wanted), Some(&same[1]));
    }
}
