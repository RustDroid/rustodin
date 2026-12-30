//! The individual checks.

use std::collections::BTreeSet;

use rustodin_core::{ConnectionMode, DeviceFact, DeviceProfile, FirmwareFact, ModelNumber, Slot};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::{FirmwareSet, Fit, Integrity, Notice, Package, Target};
use rustodin_pit::Pit;
use serde::Serialize;

use crate::mapping::map_images;
use crate::{Check, Exception, Outcome, Report};

macro_rules! check_ids {
    ($($variant:ident => $key:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum CheckId { $($variant),+ }

        impl CheckId {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }

            #[must_use]
            pub const fn title_key(self) -> &'static str {
                match self { $(Self::$variant => concat!("check.", $key, ".title")),+ }
            }
        }
    };
}

check_ids! {
    Model => "model",
    Packages => "packages",
    Integrity => "integrity",
    Contents => "contents",
    Bootloader => "bootloader",
    Release => "release",
    Android => "android",
    SecurityPatch => "security_patch",
    Region => "region",
    Partitions => "partitions",
    PartitionTable => "partition_table",
    UserData => "user_data",
    Signature => "signature",
    Battery => "battery",
    Mode => "mode",
}

/// How the program came to know the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceIdentity {
    /// The device connected right now said it.
    #[default]
    Reported,
    /// Read over ADB before the restart into Download Mode. The user says it
    /// is the same device, but nothing proves it.
    CarriedOver,
    /// Typed by the user.
    Manual,
}

/// Everything the engine may look at.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub device: Option<&'a DeviceProfile>,
    pub identity: DeviceIdentity,
    /// Table read from the device in this session.
    pub device_pit: Option<&'a Pit>,
    pub firmware: &'a FirmwareSet,
}

/// Runs every check that applies.
#[must_use]
pub fn evaluate(context: &Context<'_>) -> Report {
    if context.firmware.is_empty() {
        return Report::new(Vec::new());
    }
    Report::new(
        [
            model,
            packages,
            integrity,
            contents,
            bootloader,
            release,
            android,
            security_patch,
            region,
            partitions,
            partition_table,
            user_data,
            signature,
            battery,
            mode,
        ]
        .into_iter()
        .filter_map(|check| check(context))
        .collect(),
    )
    .excepting(if context.firmware.looks_official() {
        Some(Exception::UnrecognizedFirmware)
    } else if context.firmware.has_only_custom_images() {
        Some(Exception::CustomImage)
    } else {
        None
    })
}

struct Answer {
    check: Check,
}

fn answer(id: CheckId, outcome: Outcome, variant: &str) -> Answer {
    let critical = matches!(
        id,
        CheckId::Model | CheckId::Bootloader | CheckId::Integrity | CheckId::Partitions
    );
    let key = format!("check.{}.{variant}", id.name());
    Answer {
        check: Check {
            id,
            outcome,
            critical,
            key,
            args: Vec::new(),
            code: None,
        },
    }
}

impl Answer {
    fn arg(mut self, name: &str, value: impl ToString) -> Self {
        self.check.args.push((name.to_owned(), value.to_string()));
        self
    }

    fn code(mut self, code: ErrorCode) -> Self {
        self.check.code = Some(code);
        self
    }

    #[expect(clippy::unnecessary_wraps, reason = "every check returns an Option")]
    fn some(self) -> Option<Check> {
        Some(self.check)
    }
}

impl Context<'_> {
    fn device_text(&self, fact: DeviceFact) -> Option<&str> {
        self.device?.text(fact)
    }

    fn firmware_text(&self, fact: FirmwareFact) -> Option<&str> {
        self.firmware.fact(fact).map(|s| s.value.as_str())
    }

    fn firmware_models(&self) -> BTreeSet<ModelNumber> {
        self.firmware
            .packages()
            .filter_map(|(_, p)| ModelNumber::parse(&p.fact(FirmwareFact::Model)?.value))
            .collect()
    }
}

fn model(context: &Context<'_>) -> Option<Check> {
    let models = context.firmware_models();
    let device = context.device.and_then(DeviceProfile::model);
    let target = context.device.and_then(Target::of);
    if let Some(target) = &target {
        let packages = context.firmware.packages().map(|(_, package)| package);
        let mut other = packages.filter(|package| package.fit(target) == Fit::OtherDevice);
        if let Some(package) = other.next() {
            return answer(CheckId::Model, Outcome::Fail, "other_device")
                .arg("file", package.file_name())
                .arg("firmware", package.origin.made_for(Some(target)))
                .arg("device", target.text())
                .code(ErrorCode::FwOtherDevice)
                .some();
        }
    }
    let custom = context.firmware.is_custom_image()
        || (models.is_empty() && context.firmware.is_single_partition());
    if custom && let Some(package) = most_telling(context.firmware, target.as_ref()) {
        return image_model(context.identity, package, target.as_ref()).some();
    }
    let (Some(device), Some(firmware)) = (device, models.first()) else {
        let missing = if models.is_empty() {
            "unknown_firmware"
        } else {
            "unknown_device"
        };
        return answer(CheckId::Model, Outcome::Unknown, missing)
            .code(ErrorCode::DevUnknownModel)
            .some();
    };
    let with_models = |a: Answer| a.arg("device", &device).arg("firmware", firmware);
    if models.iter().any(|m| *m != device) {
        let variant = if device.same_family(firmware) {
            "fail_family"
        } else {
            "fail"
        };
        return with_models(answer(CheckId::Model, Outcome::Fail, variant))
            .code(ErrorCode::FwModel)
            .some();
    }
    with_models(match context.identity {
        DeviceIdentity::Reported => answer(CheckId::Model, Outcome::Pass, "pass"),
        DeviceIdentity::CarriedOver => answer(CheckId::Model, Outcome::Attention, "carried_over"),
        DeviceIdentity::Manual => answer(CheckId::Model, Outcome::Attention, "manual"),
    })
    .some()
}

/// The image that says the most about its device, when several go together. A
/// vbmeta usually says nothing. One that raises a doubt comes first.
fn most_telling<'a>(set: &'a FirmwareSet, target: Option<&Target>) -> Option<&'a Package> {
    let packages = set.packages().map(|(_, package)| package);
    packages.min_by_key(|package| match target.map(|t| package.fit(t)) {
        Some(Fit::OtherDevice | Fit::Doubtful) => 0,
        Some(Fit::OtherVariant) => 1,
        Some(Fit::Named) => 2,
        Some(Fit::Matches) => 3,
        Some(Fit::Unknown) | None => 4,
    })
}

/// A recovery or a vbmeta that did not come from Samsung. It is made for a
/// codename, and it does not always say which one.
fn image_model(identity: DeviceIdentity, image: &Package, target: Option<&Target>) -> Answer {
    let Some(target) = target else {
        return answer(CheckId::Model, Outcome::Attention, "image_unknown_device");
    };
    let (outcome, variant) = match image.fit(target) {
        Fit::Matches => match identity {
            DeviceIdentity::Reported => (Outcome::Pass, "image_matches"),
            DeviceIdentity::CarriedOver => (Outcome::Attention, "carried_over"),
            DeviceIdentity::Manual => (Outcome::Attention, "manual"),
        },
        Fit::Named => (Outcome::Attention, "image_named"),
        Fit::OtherVariant => (Outcome::Attention, "image_variant"),
        Fit::Doubtful => (Outcome::Attention, "image_doubtful"),
        // The last one was already refused.
        Fit::Unknown | Fit::OtherDevice => (Outcome::Attention, "image"),
    };
    answer(CheckId::Model, outcome, variant)
        .arg("device", target.text())
        .arg("firmware", image.origin.made_for(Some(target)))
}

fn packages(context: &Context<'_>) -> Option<Check> {
    let models = context.firmware_models();
    if models.len() > 1 {
        let list: Vec<&str> = models.iter().map(ModelNumber::as_str).collect();
        return answer(CheckId::Packages, Outcome::Fail, "fail")
            .arg("models", list.join(", "))
            .code(ErrorCode::FwMixed)
            .some();
    }
    let missing: Vec<&str> = [Slot::Bl, Slot::Ap, Slot::Cp, Slot::Csc]
        .into_iter()
        .filter(|slot| context.firmware.stock(*slot).is_none())
        .map(Slot::label)
        .collect();
    if missing.is_empty() {
        answer(CheckId::Packages, Outcome::Pass, "pass").some()
    } else if context.firmware.is_single_partition() {
        answer(CheckId::Packages, Outcome::Attention, "image").some()
    } else {
        // Wi-Fi models have no CP, so an incomplete set is not an error.
        answer(CheckId::Packages, Outcome::Attention, "incomplete")
            .arg("missing", missing.join(", "))
            .some()
    }
}

fn integrity(context: &Context<'_>) -> Option<Check> {
    let names = |test: fn(&Integrity) -> bool| -> Vec<&str> {
        context
            .firmware
            .packages()
            .filter(|(_, p)| test(&p.integrity))
            .map(|(s, _)| s.label())
            .collect()
    };
    let broken = names(|i| matches!(i, Integrity::Mismatch { .. }));
    let pending = names(|i| matches!(i, Integrity::NotChecked));
    let without = names(|i| matches!(i, Integrity::NoChecksum));
    if !broken.is_empty() {
        answer(CheckId::Integrity, Outcome::Fail, "fail")
            .arg("slots", broken.join(", "))
            .code(ErrorCode::FwChecksum)
    } else if !pending.is_empty() {
        answer(CheckId::Integrity, Outcome::Unknown, "unknown").arg("slots", pending.join(", "))
    } else if !without.is_empty() {
        answer(CheckId::Integrity, Outcome::Attention, "attention")
            .arg("slots", without.join(", "))
            .code(ErrorCode::FwNoChecksum)
    } else {
        answer(CheckId::Integrity, Outcome::Pass, "pass")
    }
    .some()
}

fn contents(context: &Context<'_>) -> Option<Check> {
    let mut borrowed = None;
    for (slot, package) in context.firmware.packages() {
        let elsewhere = package.kind.value.slot().is_some_and(|own| own != slot);
        if elsewhere && package.kind.value.is_single_partition() {
            borrowed.get_or_insert((slot, package.kind.value));
            continue;
        }
        if elsewhere {
            return answer(CheckId::Contents, Outcome::Fail, "wrong_slot")
                .arg("slot", slot)
                .arg("kind", package.kind.value)
                .code(ErrorCode::FwUnrecognized)
                .some();
        }
        if package.kind.value.slot().is_none() {
            return answer(CheckId::Contents, Outcome::Attention, "unknown_kind")
                .arg("slot", slot)
                .some();
        }
        if let Some(Notice::NameDisagrees { claimed, found }) = package.notices.first() {
            return answer(CheckId::Contents, Outcome::Attention, "misleading_name")
                .arg("claimed", claimed)
                .arg("found", found)
                .some();
        }
    }
    match borrowed {
        Some((slot, kind)) => answer(CheckId::Contents, Outcome::Pass, "borrowed")
            .arg("slot", slot)
            .arg("kind", kind),
        None => answer(CheckId::Contents, Outcome::Pass, "pass"),
    }
    .some()
}

fn bootloader(context: &Context<'_>) -> Option<Check> {
    let writes_bootloader = context.firmware.stock(Slot::Bl).is_some();
    let firmware = context
        .firmware_text(FirmwareFact::BootloaderRevision)
        .and_then(|v| v.parse::<u8>().ok());
    let device = context
        .device_text(DeviceFact::BootloaderRevision)
        .and_then(|v| v.parse::<u8>().ok())
        .or_else(|| {
            context
                .device
                .and_then(DeviceProfile::bootloader)
                .map(|v| v.bootloader)
        });
    let (Some(device), Some(firmware)) = (device, firmware) else {
        if context.firmware.is_single_partition() {
            return answer(CheckId::Bootloader, Outcome::Attention, "image").some();
        }
        return answer(CheckId::Bootloader, Outcome::Unknown, "unknown")
            .code(ErrorCode::FwBootUnknown)
            .some();
    };
    let result = match firmware.cmp(&device) {
        std::cmp::Ordering::Less => {
            // Such an image keeps the version of the firmware it was built
            // from, which says little about whether the device accepts it.
            let variant = if context.firmware.has_only_custom_images() {
                "fail_image"
            } else {
                "fail"
            };
            answer(CheckId::Bootloader, Outcome::Fail, variant).code(ErrorCode::FwBootOlder)
        }
        // The revision fuse only counts up, so this step cannot be undone.
        std::cmp::Ordering::Greater if writes_bootloader => {
            answer(CheckId::Bootloader, Outcome::Attention, "newer")
        }
        _ => answer(CheckId::Bootloader, Outcome::Pass, "pass"),
    };
    result
        .arg("device", device)
        .arg("firmware", firmware)
        .some()
}

/// BL, AP and CSC of one release share the end of the version string. CP is
/// allowed to differ, since Samsung ships unchanged modems with new releases.
fn release(context: &Context<'_>) -> Option<Check> {
    let versions: Vec<_> = context
        .firmware
        .versions()
        .filter(|(slot, _)| matches!(slot, Slot::Bl | Slot::Ap | Slot::Csc))
        .collect();
    let (_, first) = versions.first()?;
    if versions.len() < 2 {
        return None;
    }
    let list: Vec<String> = versions
        .iter()
        .map(|(slot, v)| format!("{slot} {}", v.value))
        .collect();
    let same = versions
        .iter()
        .all(|(_, v)| v.value.suffix() == first.value.suffix());
    if same {
        answer(CheckId::Release, Outcome::Pass, "pass").arg("release", first.value.suffix())
    } else {
        answer(CheckId::Release, Outcome::Attention, "attention").arg("versions", list.join(", "))
    }
    .some()
}

fn android(context: &Context<'_>) -> Option<Check> {
    let major = |text: &str| text.split('.').next()?.trim().parse::<u32>().ok();
    let device = context
        .device_text(DeviceFact::AndroidVersion)
        .and_then(major);
    let firmware = context
        .firmware_text(FirmwareFact::AndroidVersion)
        .and_then(major);
    let (Some(device), Some(firmware)) = (device, firmware) else {
        return answer(CheckId::Android, Outcome::Unknown, "unknown").some();
    };
    let result = match firmware.cmp(&device) {
        std::cmp::Ordering::Less => answer(CheckId::Android, Outcome::Attention, "older"),
        std::cmp::Ordering::Equal => answer(CheckId::Android, Outcome::Pass, "same"),
        std::cmp::Ordering::Greater => answer(CheckId::Android, Outcome::Pass, "newer"),
    };
    result
        .arg("device", device)
        .arg("firmware", firmware)
        .some()
}

/// Compares `YYYY-MM`, since boot headers carry no day.
fn security_patch(context: &Context<'_>) -> Option<Check> {
    let month = |text: &str| {
        text.get(..7)
            .filter(|m| m.as_bytes()[4] == b'-')
            .map(str::to_owned)
    };
    let device = context
        .device_text(DeviceFact::SecurityPatch)
        .and_then(month);
    let firmware = context
        .firmware_text(FirmwareFact::SecurityPatch)
        .and_then(month);
    let (Some(device), Some(firmware)) = (device, firmware) else {
        return answer(CheckId::SecurityPatch, Outcome::Unknown, "unknown").some();
    };
    let (outcome, variant) = if firmware < device {
        (Outcome::Attention, "older")
    } else {
        (Outcome::Pass, "pass")
    };
    answer(CheckId::SecurityPatch, outcome, variant)
        .arg("device", device)
        .arg("firmware", firmware)
        .some()
}

/// The device reports `ZTO/OXM`: the active code and the multi-CSC group.
fn region(context: &Context<'_>) -> Option<Check> {
    context.firmware.stock(Slot::Csc)?;
    let Some(firmware) = context.firmware_text(FirmwareFact::Csc) else {
        return answer(CheckId::Region, Outcome::Unknown, "unknown_firmware").some();
    };
    let Some(device) = context.device_text(DeviceFact::Csc) else {
        return answer(CheckId::Region, Outcome::Unknown, "unknown_device")
            .arg("firmware", firmware)
            .some();
    };
    let mut codes = device.split(['/', ',', ' ']);
    if codes
        .clone()
        .any(|code| code.eq_ignore_ascii_case(firmware))
    {
        answer(CheckId::Region, Outcome::Pass, "pass")
    } else if firmware.starts_with('O') && codes.nth(1).is_none() {
        // In Download Mode a device names only its region, such as `EUX`, and
        // codes such as `OXM` stand for a group of regions.
        answer(CheckId::Region, Outcome::Unknown, "group")
    } else {
        answer(CheckId::Region, Outcome::Attention, "attention").code(ErrorCode::FwCsc)
    }
    .arg("device", device)
    .arg("firmware", firmware)
    .some()
}

fn partitions(context: &Context<'_>) -> Option<Check> {
    let Some(pit) = context.device_pit else {
        return answer(CheckId::Partitions, Outcome::Unknown, "unknown").some();
    };
    let mapping = map_images(context.firmware, pit);
    if !mapping.unmapped.is_empty() {
        let files: Vec<&str> = mapping.unmapped.iter().map(|(_, f)| f.as_str()).collect();
        return answer(CheckId::Partitions, Outcome::Fail, "unmapped")
            .arg("files", files.join(", "))
            .code(ErrorCode::PitUnmapped)
            .some();
    }
    if let Some((file, len, capacity)) = mapping.too_large.first() {
        return answer(CheckId::Partitions, Outcome::Fail, "too_large")
            .arg("file", file)
            .arg("size", rustodin_core::format::bytes(*len))
            .arg("capacity", rustodin_core::format::bytes(*capacity))
            .code(ErrorCode::PitTooLarge)
            .some();
    }
    let detail = if mapping.copies.is_empty() {
        "pass"
    } else {
        "pass_copies"
    };
    answer(CheckId::Partitions, Outcome::Pass, detail)
        .arg("count", mapping.planned.len())
        .arg("copies", mapping.copies.join(", "))
        .some()
}

/// Only applies when both tables are known.
fn partition_table(context: &Context<'_>) -> Option<Check> {
    let (device, (_, firmware)) = (context.device_pit?, context.firmware.pit.as_ref()?);
    let differences = device.differences(firmware);
    if differences.is_empty() {
        return answer(CheckId::PartitionTable, Outcome::Pass, "pass").some();
    }
    let shown: Vec<&str> = differences.iter().take(6).map(String::as_str).collect();
    answer(CheckId::PartitionTable, Outcome::Attention, "attention")
        .arg("count", differences.len())
        .arg("partitions", shown.join(", "))
        .code(ErrorCode::PitDifferent)
        .some()
}

fn user_data(context: &Context<'_>) -> Option<Check> {
    if context.firmware.erases_data() {
        answer(CheckId::UserData, Outcome::Attention, "erased").code(ErrorCode::FwData)
    } else if context.firmware.stock(Slot::Csc).is_some() {
        answer(CheckId::UserData, Outcome::Pass, "kept")
    } else {
        answer(CheckId::UserData, Outcome::Pass, "not_selected")
    }
    .some()
}

/// Only a missing signer block is evidence of anything. Its presence is not,
/// because the signature itself is not verified here.
///
/// A bootloader that is said to be locked does not block the image. Only
/// Android says so, and modified systems say it on unlocked devices as well.
/// The device itself refuses the image when it is really locked.
fn signature(context: &Context<'_>) -> Option<Check> {
    if !context.firmware.has_custom_image() {
        return answer(CheckId::Signature, Outcome::Pass, "bootloader_decides").some();
    }
    let result = match context.device_text(DeviceFact::BootloaderLock) {
        Some("locked") => {
            answer(CheckId::Signature, Outcome::Attention, "locked").code(ErrorCode::DevLocked)
        }
        Some(_) => answer(CheckId::Signature, Outcome::Attention, "unlocked"),
        None => answer(CheckId::Signature, Outcome::Attention, "unknown_lock")
            .code(ErrorCode::DevLocked),
    };
    result.some()
}

fn battery(context: &Context<'_>) -> Option<Check> {
    context.device?;
    let Some(level) = context.device.and_then(DeviceProfile::battery_percent) else {
        return answer(CheckId::Battery, Outcome::Unknown, "unknown").some();
    };
    let result = if level < 50 {
        answer(CheckId::Battery, Outcome::Attention, "low").code(ErrorCode::DevBattery)
    } else {
        answer(CheckId::Battery, Outcome::Pass, "pass")
    };
    result.arg("level", level).some()
}

fn mode(context: &Context<'_>) -> Option<Check> {
    let mode = context.device?.mode;
    if mode == ConnectionMode::Download {
        return answer(CheckId::Mode, Outcome::Pass, "pass").some();
    }
    answer(CheckId::Mode, Outcome::Attention, "attention")
        .code(ErrorCode::DevMode)
        .some()
}
