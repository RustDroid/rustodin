use std::path::PathBuf;

use rustodin_core::{
    AppState, ConnectionMode, DeviceFact, DeviceProfile, FirmwareFact, FirmwareKind, Slot, Sourced,
};
use rustodin_diagnostics::{Diagnosis, ErrorCode};
use rustodin_firmware::{FirmwareSet, Fit, Integrity, OtaPackage, Package, Target};
use rustodin_pit::Pit;
use rustodin_simulator::Scenario;
use rustodin_validator::{DeviceIdentity, Report, Verdict};
use std::sync::Arc;

/// Everything a screen can show, frozen at one moment.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub state: AppState,
    pub device: Option<Arc<DeviceProfile>>,
    pub identity: DeviceIdentity,
    /// Text of the ID:COM field.
    pub port: Option<String>,
    pub simulator: Option<Scenario>,
    pub session_open: bool,
    /// The device has to enter Download Mode again before it answers.
    pub session_used: bool,
    pub firmware: Arc<FirmwareSet>,
    pub report: Option<Arc<Report>>,
    pub device_pit: Option<Arc<Pit>>,
    /// Bytes of the PIT exactly as received, for saving.
    pub device_pit_raw: Option<Arc<Vec<u8>>>,
    pub last_problem: Option<Arc<Diagnosis>>,
    pub unstable_usb: bool,
    /// Brand of a connected phone that is not a Samsung, when there is no
    /// Samsung device.
    pub other_brand: Option<String>,
    /// Whether the last dry run covered exactly the current selection.
    pub rehearsed: bool,
    /// Files that were not loaded, because their names are about another
    /// device, until the user says what to do with them.
    pub doubtful: Option<Arc<Doubtful>>,
    /// Package chosen for a sideload.
    pub sideload: Option<Arc<OtaPackage>>,
    /// Whether the ADB server of this computer answered the last time.
    pub adb_answers: bool,
    /// Folder of the installation logs copied last.
    pub install_logs: Option<PathBuf>,
}

/// Files that say nothing inside and whose names are about another device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doubtful {
    pub files: Vec<DoubtfulFile>,
    /// The field that the user chose for them, if any.
    pub slot: Option<Slot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubtfulFile {
    pub path: PathBuf,
    pub name: String,
    /// `Galaxy S20 FE (r8q)`
    pub made_for: String,
}

/// What one of the five rows of the main window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    pub slot: Slot,
    pub path: PathBuf,
    pub file_name: String,
    pub kind: FirmwareKind,
    pub len: u64,
    pub version: Option<String>,
    pub integrity: Integrity,
    /// The devices it was made for. Empty when it does not say.
    pub made_for: String,
    /// `None` without a device to compare with.
    pub fit: Option<Fit>,
}

impl Snapshot {
    /// The device that files are compared with.
    #[must_use]
    pub fn target(&self) -> Option<Target> {
        self.device.as_deref().and_then(Target::of)
    }

    /// Whether Android said that the bootloader is locked, which is not always
    /// true on a modified system.
    #[must_use]
    pub fn says_locked(&self) -> bool {
        let device = self.device.as_deref();
        device.and_then(|d| d.text(DeviceFact::BootloaderLock)) == Some("locked")
    }

    #[must_use]
    pub fn slot(&self, slot: Slot) -> Option<SlotView> {
        let package = self.firmware.slots.get(&slot)?;
        let target = self.target();
        Some(SlotView {
            slot,
            path: package.path.clone(),
            file_name: package.file_name(),
            kind: package.kind.value,
            len: package.len,
            version: package.version.as_ref().map(|v| v.value.raw.clone()),
            integrity: package.integrity.clone(),
            made_for: package.origin.made_for(target.as_ref()),
            fit: target.map(|target| package.fit(&target)),
        })
    }

    #[must_use]
    pub fn package(&self, slot: Slot) -> Option<&Package> {
        self.firmware.slots.get(&slot)
    }

    #[must_use]
    pub fn firmware_fact(&self, fact: FirmwareFact) -> Option<&Sourced<String>> {
        self.firmware.fact(fact)
    }

    /// Whether a flash may start, or the reason it may not. `hardware` is the
    /// setting that allows writing to physical devices.
    #[must_use]
    pub fn flash_blocker(&self, hardware: bool) -> Option<ErrorCode> {
        if self.firmware.is_empty() {
            return Some(ErrorCode::FwEmpty);
        }
        if self.state.is_busy() {
            return Some(ErrorCode::SysState);
        }
        if self.simulator.is_none() {
            if self
                .device
                .as_ref()
                .is_none_or(|d| d.mode != ConnectionMode::Download)
            {
                return Some(ErrorCode::DevMode);
            }
            if !hardware {
                return Some(ErrorCode::SecNotAuthorized);
            }
        }
        match self.report.as_ref().map(|r| r.verdict) {
            Some(Verdict::Incompatible) => Some(ErrorCode::SecBlocked),
            _ => None,
        }
    }

    /// The table to show: the one from the device, or the firmware's own.
    #[must_use]
    pub fn any_pit(&self) -> Option<(&Pit, bool)> {
        self.device_pit
            .as_deref()
            .map(|pit| (pit, true))
            .or_else(|| self.firmware.pit.as_ref().map(|(_, pit)| (pit, false)))
    }
}
