use std::path::PathBuf;

use rustodin_core::{AppState, DeviceProfile, FirmwareFact, FirmwareKind, Slot, Sourced};
use rustodin_diagnostics::Diagnosis;
use rustodin_firmware::{FirmwareSet, Integrity, Package};
use rustodin_pit::Pit;
use rustodin_simulator::Scenario;
use rustodin_validator::{DeviceIdentity, Report};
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
    pub firmware: Arc<FirmwareSet>,
    pub report: Option<Arc<Report>>,
    pub device_pit: Option<Arc<Pit>>,
    /// Bytes of the PIT exactly as received, for saving.
    pub device_pit_raw: Option<Arc<Vec<u8>>>,
    pub last_problem: Option<Arc<Diagnosis>>,
    pub unstable_usb: bool,
    /// Whether the last dry run covered exactly the current selection.
    pub rehearsed: bool,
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
}

impl Snapshot {
    #[must_use]
    pub fn slot(&self, slot: Slot) -> Option<SlotView> {
        let package = self.firmware.slots.get(&slot)?;
        Some(SlotView {
            slot,
            path: package.path.clone(),
            file_name: package.file_name(),
            kind: package.kind.value,
            len: package.len,
            version: package.version.as_ref().map(|v| v.value.raw.clone()),
            integrity: package.integrity.clone(),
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

    /// The table to show: the one from the device, or the firmware's own.
    #[must_use]
    pub fn any_pit(&self) -> Option<(&Pit, bool)> {
        self.device_pit
            .as_deref()
            .map(|pit| (pit, true))
            .or_else(|| self.firmware.pit.as_ref().map(|(_, pit)| (pit, false)))
    }
}
