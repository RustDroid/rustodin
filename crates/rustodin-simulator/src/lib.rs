//! A Samsung device in Download Mode that exists only in memory.
//!
//! The simulator speaks the same protocol as `rustodin-protocol`, seen from the
//! other side, and is strict about it: anything out of order is refused and
//! recorded. It proves that Rustodin follows its own understanding of the
//! protocol. It proves nothing about real devices, and every screen that uses
//! it says so.

mod device;
mod profile;
mod samples;
#[cfg(all(target_os = "linux", feature = "usbip"))]
pub mod usbip;

pub use device::{SimulatedDevice, SimulatedTransport, Written};
pub use profile::{MODEL, UNIT, VERSION, partition_table, profile};
pub use samples::{SampleSet, write_samples};

use serde::{Deserialize, Serialize};

/// How the simulated flash should end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scenario {
    #[default]
    Success,
    /// The device is a different model from the one the firmware is for.
    IncompatibleFirmware,
    /// The bootloader is unlocked, so custom images are accepted.
    UnlockedBootloader,
    /// The cable is pulled in the middle of an image.
    Disconnect,
    /// The device stops answering in the middle of an image.
    Timeout,
    /// The package was damaged on disk.
    CorruptFile,
    /// The device reports a write error.
    TransferError,
    /// The device rejects the image after receiving it.
    VerificationFailure,
}

impl Scenario {
    pub const ALL: [Self; 8] = [
        Self::Success,
        Self::IncompatibleFirmware,
        Self::UnlockedBootloader,
        Self::Disconnect,
        Self::Timeout,
        Self::CorruptFile,
        Self::TransferError,
        Self::VerificationFailure,
    ];

    /// The name used on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::IncompatibleFirmware => "incompatible-firmware",
            Self::UnlockedBootloader => "unlocked-bootloader",
            Self::Disconnect => "disconnect",
            Self::Timeout => "timeout",
            Self::CorruptFile => "corrupt-file",
            Self::TransferError => "transfer-error",
            Self::VerificationFailure => "verification-failure",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Translation key of the label.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Success => "scenario.success",
            Self::IncompatibleFirmware => "scenario.incompatible_firmware",
            Self::UnlockedBootloader => "scenario.unlocked_bootloader",
            Self::Disconnect => "scenario.disconnect",
            Self::Timeout => "scenario.timeout",
            Self::CorruptFile => "scenario.corrupt_file",
            Self::TransferError => "scenario.transfer_error",
            Self::VerificationFailure => "scenario.verification_failure",
        }
    }
}
