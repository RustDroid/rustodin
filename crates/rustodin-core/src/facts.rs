//! Facts about a device or a firmware package, each with its origin.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{FirmwareVersion, ModelNumber};

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Android system property read over authorized ADB.
    AdbProperty,
    /// Android service output, such as `dumpsys battery`.
    AdbService,
    /// USB descriptors.
    Usb,
    /// The device's answer to a Download Mode query.
    DownloadMode,
    /// Structure or contents of the file.
    FileContent,
    /// AVB metadata inside an image.
    Avb,
    /// Android boot image header.
    BootHeader,
    /// Samsung signer block at the end of an image.
    SignerBlock,
    /// Derived from a firmware version string.
    VersionString,
    /// Only the file name says so.
    FileName,
    /// The built-in list of Samsung models, looked up by number.
    Catalog,
    /// The built-in simulator.
    Simulator,
}

impl Source {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::AdbProperty => "source.adb_property",
            Self::AdbService => "source.adb_service",
            Self::Usb => "source.usb",
            Self::DownloadMode => "source.download_mode",
            Self::FileContent => "source.file_content",
            Self::Avb => "source.avb",
            Self::BootHeader => "source.boot_header",
            Self::SignerBlock => "source.signer_block",
            Self::VersionString => "source.version_string",
            Self::FileName => "source.file_name",
            Self::Catalog => "source.catalog",
            Self::Simulator => "source.simulator",
        }
    }
}

/// How far a value can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Low => "confidence.low",
            Self::Medium => "confidence.medium",
            Self::High => "confidence.high",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sourced<T> {
    pub value: T,
    pub source: Source,
    pub confidence: Confidence,
}

impl<T> Sourced<T> {
    pub const fn new(value: T, source: Source, confidence: Confidence) -> Self {
        Self {
            value,
            source,
            confidence,
        }
    }
}

macro_rules! fact_enum {
    ($(#[$meta:meta])* $name:ident, $prefix:literal, { $($variant:ident => $key:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            /// Every fact, in display order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Translation key of the label.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self { $(Self::$variant => concat!($prefix, $key)),+ }
            }
        }
    };
}

fact_enum!(
    /// Everything the Device Information tab can show.
    DeviceFact, "device.", {
        Manufacturer => "manufacturer",
        MarketingName => "marketing_name",
        Model => "model",
        Codename => "codename",
        Architecture => "architecture",
        Processor => "processor",
        AndroidVersion => "android",
        OneUi => "one_ui",
        SecurityPatch => "security_patch",
        BuildNumber => "build_number",
        Bootloader => "bootloader",
        BootloaderRevision => "bootloader_revision",
        Baseband => "baseband",
        Csc => "csc",
        BootloaderLock => "bootloader_lock",
        VerifiedBoot => "verified_boot",
        KnoxWarranty => "knox_warranty",
        UsbSpeed => "usb_speed",
        BatteryLevel => "battery_level",
        BatteryTemperature => "battery_temperature",
        Storage => "storage",
        Serial => "serial",
    }
);

fact_enum!(
    /// Everything the Firmware Information panel can show.
    FirmwareFact, "firmware.", {
        Model => "model",
        AndroidVersion => "android",
        OneUi => "one_ui",
        BuildNumber => "build_number",
        Codename => "codename",
        BootloaderRevision => "bootloader_revision",
        SecurityPatch => "security_patch",
        Csc => "csc",
        Region => "region",
        BuildDate => "build_date",
        BuildType => "build_type",
    }
);

impl DeviceFact {
    /// Facts that identify one physical unit and are masked by default.
    #[must_use]
    pub const fn is_personal(self) -> bool {
        matches!(self, Self::Serial)
    }
}

/// How the device is currently reachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    #[default]
    Disconnected,
    /// Android is running and this computer is authorized for USB debugging.
    AndroidAdb,
    /// Android is running but USB debugging still needs the user's approval.
    AdbUnauthorized,
    /// Android is running without USB debugging.
    AndroidUsb,
    /// Android or a recovery offers ADB, and this computer does not reach it
    /// yet.
    AdbWaiting,
    Recovery,
    Sideload,
    Download,
    /// A Samsung device in a mode Rustodin does not recognize.
    Other,
}

impl ConnectionMode {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Disconnected => "mode.disconnected",
            Self::AndroidAdb => "mode.android_adb",
            Self::AdbUnauthorized => "mode.adb_unauthorized",
            Self::AndroidUsb => "mode.android_usb",
            Self::AdbWaiting => "mode.adb_waiting",
            Self::Recovery => "mode.recovery",
            Self::Sideload => "mode.sideload",
            Self::Download => "mode.download",
            Self::Other => "mode.other",
        }
    }

    #[must_use]
    pub const fn is_connected(self) -> bool {
        !matches!(self, Self::Disconnected)
    }

    /// Whether the authorized ADB reboot service can be used.
    #[must_use]
    pub const fn accepts_adb_commands(self) -> bool {
        matches!(self, Self::AndroidAdb | Self::Recovery)
    }
}

/// What is known about the connected device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub mode: ConnectionMode,
    pub facts: BTreeMap<DeviceFact, Sourced<String>>,
    /// True when the built-in simulator produced this profile.
    pub simulated: bool,
}

impl DeviceProfile {
    #[must_use]
    pub fn new(mode: ConnectionMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Records a fact. A stronger value is never replaced by a weaker one.
    pub fn set(
        &mut self,
        fact: DeviceFact,
        value: impl Into<String>,
        source: Source,
        confidence: Confidence,
    ) {
        let value = value.into();
        let value = value.trim();
        if value.is_empty() {
            return;
        }
        if self
            .facts
            .get(&fact)
            .is_some_and(|known| known.confidence > confidence)
        {
            return;
        }
        self.facts
            .insert(fact, Sourced::new(value.to_owned(), source, confidence));
    }

    #[must_use]
    pub fn get(&self, fact: DeviceFact) -> Option<&Sourced<String>> {
        self.facts.get(&fact)
    }

    #[must_use]
    pub fn text(&self, fact: DeviceFact) -> Option<&str> {
        self.get(fact).map(|s| s.value.as_str())
    }

    #[must_use]
    pub fn model(&self) -> Option<ModelNumber> {
        self.text(DeviceFact::Model).and_then(ModelNumber::parse)
    }

    /// The installed bootloader version, when the device reports the full string.
    #[must_use]
    pub fn bootloader(&self) -> Option<FirmwareVersion> {
        self.text(DeviceFact::Bootloader)
            .and_then(FirmwareVersion::parse)
    }

    #[must_use]
    pub fn battery_percent(&self) -> Option<u8> {
        self.text(DeviceFact::BatteryLevel)?
            .trim_end_matches('%')
            .trim()
            .parse()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weaker_evidence_never_overrides_stronger() {
        let mut profile = DeviceProfile::new(ConnectionMode::AndroidAdb);
        profile.set(
            DeviceFact::Model,
            "SM-S918B",
            Source::AdbProperty,
            Confidence::High,
        );
        profile.set(DeviceFact::Model, "SM-S911B", Source::Usb, Confidence::Low);
        assert_eq!(profile.model().unwrap().as_str(), "SM-S918B");
        profile.set(
            DeviceFact::Model,
            "SM-S916B",
            Source::DownloadMode,
            Confidence::High,
        );
        assert_eq!(profile.model().unwrap().as_str(), "SM-S916B");
    }

    #[test]
    fn blank_values_are_unavailable_not_empty() {
        let mut profile = DeviceProfile::default();
        profile.set(
            DeviceFact::Csc,
            "   ",
            Source::AdbProperty,
            Confidence::High,
        );
        assert!(profile.get(DeviceFact::Csc).is_none());
    }

    #[test]
    fn battery_accepts_a_percent_sign() {
        let mut profile = DeviceProfile::default();
        profile.set(
            DeviceFact::BatteryLevel,
            "83 %",
            Source::AdbService,
            Confidence::High,
        );
        assert_eq!(profile.battery_percent(), Some(83));
    }
}
