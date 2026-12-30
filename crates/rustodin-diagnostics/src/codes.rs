//! The error catalog. Texts live in `locales/<language>/errors.toml`; what the
//! program itself needs to decide something lives here.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Nothing was harmed and the fix is usually simple.
    Warning,
    Error,
    /// The device may be left unable to start Android.
    Critical,
}

impl Severity {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Warning => "severity.warning",
            Self::Error => "severity.error",
            Self::Critical => "severity.critical",
        }
    }
}

/// Whether the user may simply try again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Retry {
    Safe,
    AfterFix,
    /// Only after bringing the device back to a known state.
    AfterRecovery,
    Never,
}

impl Retry {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Safe => "retry.safe",
            Self::AfterFix => "retry.after_fix",
            Self::AfterRecovery => "retry.after_recovery",
            Self::Never => "retry.never",
        }
    }
}

macro_rules! catalog {
    ($($variant:ident = $code:literal, $severity:ident, $retry:ident, $guide:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum ErrorCode { $($variant),+ }

        impl ErrorCode {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// `FW-BOOT-002`
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $code),+ }
            }

            #[must_use]
            pub const fn severity(self) -> Severity {
                match self { $(Self::$variant => Severity::$severity),+ }
            }

            #[must_use]
            pub const fn retry(self) -> Retry {
                match self { $(Self::$variant => Retry::$retry),+ }
            }

            /// Offline guide that explains how to fix it.
            #[must_use]
            pub const fn guide(self) -> &'static str {
                match self { $(Self::$variant => $guide),+ }
            }
        }
    };
}

catalog! {
    UsbNotFound = "USB-001", Warning, Safe, "device-not-detected";
    UsbDisconnected = "USB-002", Error, AfterFix, "usb-disconnected";
    UsbTimeout = "USB-003", Error, AfterFix, "usb-disconnected";
    UsbInterface = "USB-004", Error, AfterFix, "device-not-detected";
    UsbTransfer = "USB-005", Error, AfterFix, "usb-disconnected";
    UsbMultiple = "USB-006", Warning, AfterFix, "device-not-detected";
    UsbUnstable = "USB-007", Warning, AfterFix, "usb-disconnected";

    DrvPermission = "DRV-001", Error, AfterFix, "driver";
    DrvMissing = "DRV-002", Error, AfterFix, "driver";
    DrvBusy = "DRV-003", Error, AfterFix, "driver";
    DrvUnsupported = "DRV-004", Error, AfterFix, "driver";

    FwUnrecognized = "FW-001", Error, AfterFix, "firmware-files";
    FwArchive = "FW-002", Error, AfterFix, "corrupted-firmware";
    FwChecksum = "FW-003", Error, AfterFix, "corrupted-firmware";
    FwUnsafeName = "FW-004", Error, Never, "corrupted-firmware";
    FwLimit = "FW-005", Error, Never, "corrupted-firmware";
    FwLz4 = "FW-006", Error, AfterFix, "corrupted-firmware";
    FwSparse = "FW-007", Error, AfterFix, "corrupted-firmware";
    FwTruncated = "FW-008", Error, AfterFix, "corrupted-firmware";
    FwEncrypted = "FW-009", Error, AfterFix, "firmware-files";
    FwMixed = "FW-010", Error, AfterFix, "check-compatibility";
    FwNoChecksum = "FW-011", Warning, Safe, "firmware-files";
    FwEmpty = "FW-012", Error, AfterFix, "firmware-files";
    FwNotPackage = "FW-013", Error, AfterFix, "adb-sideload";
    FwOtherDevice = "FW-014", Error, Never, "model-mismatch";
    FwModel = "FW-MODEL-001", Critical, Never, "model-mismatch";
    FwBootUnknown = "FW-BOOT-001", Warning, AfterFix, "bootloader-incompatible";
    FwBootOlder = "FW-BOOT-002", Critical, Never, "bootloader-incompatible";
    FwCsc = "FW-CSC-001", Warning, Safe, "csc-home-csc";
    FwData = "FW-DATA-001", Warning, Safe, "data-loss";

    PitMagic = "PIT-001", Error, AfterFix, "partition-errors";
    PitTruncated = "PIT-002", Error, AfterFix, "partition-errors";
    PitLimit = "PIT-003", Error, Never, "partition-errors";
    PitRead = "PIT-004", Error, AfterFix, "partition-errors";
    PitUnmapped = "PIT-005", Critical, Never, "partition-errors";
    PitTooLarge = "PIT-006", Critical, Never, "partition-errors";
    PitDifferent = "PIT-007", Warning, AfterFix, "partition-errors";

    IoRead = "IO-001", Error, AfterFix, "corrupted-firmware";
    IoWrite = "IO-002", Error, AfterFix, "prepare-computer";
    IoSpace = "IO-003", Error, AfterFix, "prepare-computer";
    IoChanged = "IO-004", Error, AfterFix, "firmware-files";

    DevHandshake = "DEV-001", Error, AfterFix, "download-mode";
    DevReply = "DEV-002", Error, AfterFix, "failure-codes";
    DevMode = "DEV-003", Warning, AfterFix, "download-mode";
    DevUnknownModel = "DEV-004", Warning, AfterFix, "check-model";
    DevBattery = "DEV-005", Warning, AfterFix, "prepare-computer";
    DevLocked = "DEV-006", Error, Never, "unlock-requirements";
    DevOtherBrand = "DEV-007", Warning, AfterFix, "device-not-detected";
    DevProtocol = "DEV-008", Error, Never, "failure-codes";

    AdbServer = "ADB-001", Warning, AfterFix, "usb-debugging";
    AdbUnauthorized = "ADB-002", Warning, AfterFix, "usb-debugging";
    AdbOffline = "ADB-003", Warning, AfterFix, "usb-debugging";
    AdbCommand = "ADB-004", Error, AfterFix, "usb-debugging";
    AdbMissing = "ADB-005", Warning, AfterFix, "usb-debugging";
    AdbDownload = "ADB-006", Error, AfterFix, "usb-debugging";
    SideloadMode = "ADB-007", Warning, AfterFix, "adb-sideload";
    SideloadWait = "ADB-008", Error, Safe, "adb-sideload";
    SideloadFailed = "ADB-009", Critical, AfterRecovery, "adb-sideload";
    AdbHidden = "ADB-010", Warning, AfterFix, "adb-sideload";

    FlashRefused = "FLASH-001", Critical, AfterRecovery, "failure-codes";
    FlashWrite = "FLASH-002", Critical, AfterRecovery, "failure-codes";
    FlashAuth = "FLASH-003", Critical, AfterRecovery, "failure-codes";
    FlashSize = "FLASH-004", Critical, AfterRecovery, "failure-codes";
    FlashSequence = "FLASH-005", Critical, AfterRecovery, "failure-codes";
    FlashInterrupted = "FLASH-006", Critical, AfterRecovery, "device-not-booting";
    FlashSource = "FLASH-007", Critical, AfterRecovery, "corrupted-firmware";
    FlashReboot = "FLASH-008", Warning, Safe, "stuck-in-download-mode";

    SecNotAuthorized = "SEC-001", Error, AfterFix, "flash-stock-rom";
    SecBlocked = "SEC-002", Error, Never, "check-compatibility";

    SysState = "SYS-001", Error, Safe, "failure-codes";
    SysInternal = "SYS-002", Error, Safe, "failure-codes";
    SysCancelled = "SYS-003", Warning, Safe, "follow-progress";

    CfgRead = "CFG-001", Warning, Safe, "prepare-computer";
    CfgWrite = "CFG-002", Warning, AfterFix, "prepare-computer";
}

impl ErrorCode {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        Self::ALL
            .iter()
            .copied()
            .find(|code| code.as_str().eq_ignore_ascii_case(text))
    }

    /// `FW`, `USB`...
    #[must_use]
    pub fn category(self) -> &'static str {
        self.as_str().split('-').next().unwrap_or_default()
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown error code {text}")))
    }
}
