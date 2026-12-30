//! Turns Android's own answers into facts.

use std::collections::HashMap;

use rustodin_core::format::bytes;
use rustodin_core::{
    Confidence, ConnectionMode, DeviceFact, DeviceProfile, FirmwareVersion, Source,
};

use crate::AdbDevice;

/// Parses the `[key]: [value]` lines of `getprop`.
#[must_use]
pub fn parse_properties(output: &str) -> HashMap<String, String> {
    output
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().split_once("]: [")?;
            Some((
                key.strip_prefix('[')?.to_owned(),
                value.strip_suffix(']')?.to_owned(),
            ))
        })
        .collect()
}

/// Level in percent and temperature in tenths of a degree Celsius.
#[must_use]
pub fn parse_battery(output: &str) -> (Option<u8>, Option<i32>) {
    let field = |name: &str| {
        output
            .lines()
            .find_map(|line| line.trim().strip_prefix(name)?.trim().parse::<i32>().ok())
    };
    let level = field("level:")
        .and_then(|l| u8::try_from(l).ok())
        .filter(|l| *l <= 100);
    (level, field("temperature:"))
}

/// Total and free bytes from `df -k`.
#[must_use]
pub fn parse_storage(output: &str) -> Option<(u64, u64)> {
    let columns: Vec<&str> = output.lines().nth(1)?.split_whitespace().collect();
    let kib = |index: usize| columns.get(index)?.parse::<u64>().ok()?.checked_mul(1024);
    Some((kib(1)?, kib(3)?))
}

/// What the list of devices alone says.
pub(crate) fn from_list(device: &AdbDevice) -> DeviceProfile {
    let mut profile = DeviceProfile::new(device.state.mode());
    if let Some(model) = device.model_number() {
        profile.set(
            DeviceFact::Model,
            model.as_str(),
            Source::AdbProperty,
            Confidence::High,
        );
    }
    if let Some(codename) = &device.codename {
        profile.set(
            DeviceFact::Codename,
            codename,
            Source::AdbProperty,
            Confidence::High,
        );
    }
    profile
}

#[must_use]
pub fn profile_from(
    mode: ConnectionMode,
    properties: &str,
    battery: &str,
    storage: &str,
) -> DeviceProfile {
    let properties = parse_properties(properties);
    let mut profile = DeviceProfile::new(mode);
    let first = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| properties.get(*k).filter(|v| !v.is_empty()))
    };

    let direct: [(DeviceFact, &[&str]); 13] = [
        (DeviceFact::Manufacturer, &["ro.product.manufacturer"]),
        (
            DeviceFact::Model,
            // The first one comes from the bootloader. A custom recovery made
            // for several models may give the number of another one.
            &[
                "ro.boot.em.model",
                "ro.product.model",
                "ro.product.vendor.model",
            ],
        ),
        (
            DeviceFact::Codename,
            &["ro.product.device", "ro.product.vendor.device"],
        ),
        (DeviceFact::Architecture, &["ro.product.cpu.abi"]),
        (
            DeviceFact::Processor,
            &["ro.soc.model", "ro.hardware.chipname", "ro.board.platform"],
        ),
        (DeviceFact::AndroidVersion, &["ro.build.version.release"]),
        (
            DeviceFact::SecurityPatch,
            &["ro.build.version.security_patch"],
        ),
        (DeviceFact::BuildNumber, &["ro.build.display.id"]),
        (
            DeviceFact::Bootloader,
            &["ro.bootloader", "ro.boot.bootloader"],
        ),
        (DeviceFact::VerifiedBoot, &["ro.boot.verifiedbootstate"]),
        (
            DeviceFact::KnoxWarranty,
            &["ro.boot.warranty_bit", "ro.warranty_bit"],
        ),
        (
            DeviceFact::MarketingName,
            &["ro.product.marketname", "ro.config.marketing_name"],
        ),
        (DeviceFact::Serial, &["ro.serialno", "ro.boot.serialno"]),
    ];
    let mut set = |fact, value: &str| {
        profile.set(fact, value, Source::AdbProperty, Confidence::High);
    };
    for (fact, keys) in direct {
        if let Some(value) = first(keys) {
            set(fact, value);
        }
    }
    if let Some(version) = first(&["ro.build.version.oneui"]).and_then(|v| one_ui(v)) {
        set(DeviceFact::OneUi, &version);
    }
    // Dual SIM phones report one baseband per slot, usually the same.
    if let Some(baseband) = first(&["gsm.version.baseband"]) {
        set(
            DeviceFact::Baseband,
            baseband.split(',').next().unwrap_or(baseband),
        );
    }
    if let Some(csc) = csc(&first) {
        set(DeviceFact::Csc, &csc);
    }
    if let Some((state, confidence)) = bootloader_lock(&first) {
        profile.set(
            DeviceFact::BootloaderLock,
            state,
            Source::AdbProperty,
            confidence,
        );
    }
    if let Some(version) = profile.bootloader() {
        let revision = version.bootloader.to_string();
        profile.set(
            DeviceFact::BootloaderRevision,
            revision,
            Source::VersionString,
            Confidence::Medium,
        );
    }

    let (level, temperature) = parse_battery(battery);
    if let Some(level) = level {
        profile.set(
            DeviceFact::BatteryLevel,
            format!("{level}%"),
            Source::AdbService,
            Confidence::High,
        );
    }
    if let Some(tenths) = temperature {
        let text = format!("{:.1} °C", f64::from(tenths) / 10.0);
        profile.set(
            DeviceFact::BatteryTemperature,
            text,
            Source::AdbService,
            Confidence::High,
        );
    }
    if let Some((total, free)) = parse_storage(storage) {
        let text = format!("{} / {}", bytes(free), bytes(total));
        profile.set(
            DeviceFact::Storage,
            text,
            Source::AdbService,
            Confidence::High,
        );
    }
    profile
}

/// What Android says about the lock of the bootloader.
///
/// Modified systems often say "locked" on an unlocked device, to please apps
/// that check it, and may forget one of the properties. Nothing gains from
/// saying "unlocked" on a locked one, so that answer wins.
fn bootloader_lock<'a>(
    first: &impl Fn(&[&str]) -> Option<&'a String>,
) -> Option<(&'static str, Confidence)> {
    let locked = first(&["ro.boot.flash.locked"]);
    let says = |key: &str, value: &str| first(&[key]).is_some_and(|v| v == value);
    let unlocked = locked.is_some_and(|v| v == "0")
        || says("ro.boot.vbmeta.device_state", "unlocked")
        || says("ro.boot.verifiedbootstate", "orange");
    if unlocked {
        return Some(("unlocked", Confidence::High));
    }
    locked.map(|_| ("locked", Confidence::Medium))
}

/// `60101` is One UI 6.1.1.
fn one_ui(raw: &str) -> Option<String> {
    let number: u32 = raw.parse().ok()?;
    let (major, minor, patch) = (number / 10_000, number / 100 % 100, number % 100);
    match (major, patch) {
        (0, _) => None,
        (_, 0) => Some(format!("{major}.{minor}")),
        _ => Some(format!("{major}.{minor}.{patch}")),
    }
}

/// Active code and multi-CSC group, such as `ZTO/OXM`.
fn csc<'a>(first: &impl Fn(&[&str]) -> Option<&'a String>) -> Option<String> {
    let active = first(&["ro.csc.sales_code", "ril.sales_code"]);
    let group = first(&["ro.omc.build.version", "ril.official_cscver"])
        .and_then(|v| FirmwareVersion::parse(v))
        .map(|v| v.region);
    match (active, group) {
        (Some(active), Some(group)) => Some(format!("{active}/{group}")),
        (Some(active), None) => Some(active.clone()),
        (None, group) => group,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROPERTIES: &str = "[ro.product.model]: [SM-S918B]\r\n\
        [ro.product.device]: [dm3q]\r\n\
        [ro.build.version.release]: [14]\r\n\
        [ro.build.version.oneui]: [60100]\r\n\
        [ro.bootloader]: [S918BXXU3BWK5]\r\n\
        [ro.csc.sales_code]: [ZTO]\r\n\
        [ro.omc.build.version]: [S918BOXM3BWK5]\r\n\
        [ro.boot.flash.locked]: [1]\r\n\
        [gsm.version.baseband]: [S918BXXU3BWK5,S918BXXU3BWK5]\r\n\
        [ro.serialno]: [R5CT1234XYZ]\r\n\
        [empty]: []\r\nnoise\r\n";

    #[test]
    fn reads_a_complete_device() {
        let battery =
            "Current Battery Service state:\n  level: 83\n  scale: 100\n  temperature: 291\n";
        let storage = "Filesystem     1K-blocks     Used Available Use% Mounted on\n\
                       /dev/block/dm-50 231372780 101372780 130000000 44% /data\n";
        let profile = profile_from(ConnectionMode::AndroidAdb, PROPERTIES, battery, storage);
        let text = |f| profile.text(f);
        assert_eq!(text(DeviceFact::Model), Some("SM-S918B"));
        assert_eq!(text(DeviceFact::OneUi), Some("6.1"));
        assert_eq!(text(DeviceFact::Csc), Some("ZTO/OXM"));
        assert_eq!(text(DeviceFact::BootloaderRevision), Some("3"));
        assert_eq!(text(DeviceFact::BootloaderLock), Some("locked"));
        assert_eq!(text(DeviceFact::Baseband), Some("S918BXXU3BWK5"));
        assert_eq!(text(DeviceFact::BatteryTemperature), Some("29.1 °C"));
        assert_eq!(profile.battery_percent(), Some(83));
        assert!(text(DeviceFact::Storage).is_some());
        assert_eq!(
            text(DeviceFact::Processor),
            None,
            "absent stays unavailable"
        );
    }

    #[test]
    fn one_unlocked_answer_is_worth_more_than_a_locked_one() {
        let lock = |properties: &str| {
            let profile = profile_from(ConnectionMode::AndroidAdb, properties, "", "");
            let value = profile.get(DeviceFact::BootloaderLock)?;
            Some((value.value.clone(), value.confidence))
        };
        let locked = "[ro.boot.flash.locked]: [1]\n";
        let unlocked = Some(("unlocked".to_owned(), Confidence::High));
        assert_eq!(lock(""), None);
        assert_eq!(
            lock(locked),
            Some(("locked".to_owned(), Confidence::Medium))
        );
        assert_eq!(lock("[ro.boot.flash.locked]: [0]"), unlocked);
        for forgotten in [
            "[ro.boot.verifiedbootstate]: [orange]",
            "[ro.boot.vbmeta.device_state]: [unlocked]",
        ] {
            assert_eq!(lock(&format!("{locked}{forgotten}")), unlocked);
        }
    }

    /// `OrangeFox` on an SM-G781B. The recovery is the same for every r8q, so
    /// only the bootloader knows the model.
    #[test]
    fn a_custom_recovery_tells_the_codename() {
        let properties = "[ro.product.device]: [r8q]\n\
                          [ro.product.manufacturer]: [samsung]\n\
                          [ro.product.model]: [SAMSUNG_r8q]\n\
                          [ro.product.name]: [fox_r8q]\n";
        let recovery = |text: &str| profile_from(ConnectionMode::Recovery, text, "", "");
        let profile = recovery(properties);
        assert_eq!(profile.model(), None);
        assert_eq!(profile.text(DeviceFact::Codename), Some("r8q"));
        let profile = recovery(&format!("{properties}[ro.boot.em.model]: [SM-G781B]\n"));
        assert_eq!(profile.model().unwrap().as_str(), "SM-G781B");
    }

    #[test]
    fn nonsense_yields_nothing_instead_of_guesses() {
        let profile = profile_from(
            ConnectionMode::Recovery,
            "error: closed",
            "Can't find service",
            "df: no",
        );
        assert!(profile.facts.is_empty());
        assert_eq!(parse_battery("level: 900"), (None, None));
        assert_eq!(one_ui("0"), None);
        assert_eq!(one_ui("60101").as_deref(), Some("6.1.1"));
    }
}
