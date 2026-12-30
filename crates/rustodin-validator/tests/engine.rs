#![allow(clippy::unwrap_used)]

use rustodin_core::{Confidence, DeviceFact, DeviceProfile, Lang, Slot, Source};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::{FirmwareSet, Integrity, Job, Package, avb, ramdisk};
use rustodin_pit::Pit;
use rustodin_simulator::{MODEL, Scenario, VERSION, partition_table, profile, write_samples};
use rustodin_validator::{
    CheckId, Context, DeviceIdentity, Exception, Outcome, Report, Verdict, evaluate, map_images,
};
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    device: DeviceProfile,
    firmware: FirmwareSet,
    pit: Option<Pit>,
    identity: DeviceIdentity,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let samples = write_samples(dir.path(), false).unwrap();
        let mut firmware = FirmwareSet::new();
        for path in samples.default_choice() {
            firmware.place(Package::analyze(path, Job::quiet()).unwrap());
        }
        Self {
            dir,
            device: profile(Scenario::Success),
            firmware,
            pit: Some(partition_table()),
            identity: DeviceIdentity::Reported,
        }
    }

    fn with(mut self, fact: DeviceFact, value: &str) -> Self {
        self.device.facts.remove(&fact);
        self.device
            .set(fact, value, Source::AdbProperty, Confidence::High);
        self
    }

    fn report(&self) -> Report {
        evaluate(&Context {
            device: Some(&self.device),
            identity: self.identity,
            device_pit: self.pit.as_ref(),
            firmware: &self.firmware,
        })
    }

    fn outcome(&self, id: CheckId) -> Outcome {
        self.report().get(id).unwrap().outcome
    }
}

#[test]
fn a_matching_set_is_compatible() {
    let report = Fixture::new().report();
    assert_eq!(
        report.verdict,
        Verdict::Compatible,
        "{:#?}",
        report.reasons()
    );
}

#[test]
fn another_model_blocks_even_in_the_same_family() {
    for model in ["SM-T000Y", "SM-S918B"] {
        let report = Fixture::new().with(DeviceFact::Model, model).report();
        assert_eq!(report.verdict, Verdict::Incompatible);
        assert_eq!(report.reasons()[0].code, Some(ErrorCode::FwModel));
    }
}

#[test]
fn only_an_unrecognized_official_firmware_can_be_accepted() {
    let other = || Fixture::new().with(DeviceFact::Model, "SM-S918B");
    let official = Some(Exception::UnrecognizedFirmware);
    let exception = |fixture: &Fixture| fixture.report().exception;
    assert_eq!(exception(&Fixture::new()), None, "nothing to accept");
    assert_eq!(exception(&other()), official);
    let mut unknown = Fixture::new();
    unknown.device.facts.remove(&DeviceFact::Model);
    assert_eq!(exception(&unknown), official, "the model is unknown");

    // The same firmware with one more problem stays blocked.
    let older = other().with(DeviceFact::BootloaderRevision, "4");
    assert_eq!(exception(&older), None, "older bootloader");
    let unread = Fixture {
        pit: None,
        ..other()
    };
    assert_eq!(exception(&unread), None, "unknown partitions");
    let mut unmapped = other();
    let entries = &mut unmapped.pit.as_mut().unwrap().entries;
    entries.retain(|e| e.name != "RECOVERY");
    assert_eq!(exception(&unmapped), None, "no partition");
    for corrupt in [true, false] {
        let mut fixture = other();
        let samples = write_samples(fixture.dir.path(), corrupt).unwrap();
        let mut ap = Package::analyze(&samples.ap, Job::quiet()).unwrap();
        if !corrupt {
            ap.signed = Some(false);
        }
        fixture.firmware.assign(Slot::Ap, ap);
        assert_eq!(exception(&fixture), None, "damaged {corrupt}");
    }
}

/// A recovery or vbmeta image on its own, as people download it.
fn single_image(name: &str) -> Fixture {
    let mut fixture = Fixture::new();
    let path = fixture.dir.path().join(name);
    let vbmeta = name.starts_with("vbmeta");
    let mut data = vec![0u8; if vbmeta { 4096 } else { 1024 * 1024 }];
    data[..8].copy_from_slice(b"ANDROID!");
    if vbmeta {
        data[..4].copy_from_slice(b"AVB0");
    }
    std::fs::write(&path, data).unwrap();
    fixture.firmware = FirmwareSet::new();
    fixture
        .firmware
        .place(Package::analyze(&path, Job::quiet()).unwrap());
    fixture
}

/// A recovery and the vbmeta that goes with it usually come in two files.
#[test]
fn images_of_different_partitions_go_together() {
    let mut fixture = Fixture::new();
    let stock = std::mem::take(&mut fixture.firmware);
    let save = |name: &str, data: &[u8]| {
        let path = fixture.dir.path().join(name);
        std::fs::write(&path, data).unwrap();
        Package::analyze(&path, Job::quiet()).unwrap()
    };
    let recovery = || save("OrangeFox.img", &ramdisk::build_for_tests("", true));
    let vbmeta = || save("vbmeta.img", &avb::build_for_tests(&[]));
    for images in [[recovery(), vbmeta()], [vbmeta(), recovery()]] {
        fixture.firmware = FirmwareSet::new();
        for image in images {
            fixture.firmware.place(image);
        }
        let slots: Vec<Slot> = fixture.firmware.packages().map(|(slot, _)| slot).collect();
        assert_eq!(slots, [Slot::Ap, Slot::UserData]);
        assert!(!fixture.firmware.erases_data());
        let report = fixture.report();
        assert_eq!(report.verdict, Verdict::Attention, "{:#?}", report.checks);
        assert_eq!(
            report.get(CheckId::Contents).unwrap().outcome,
            Outcome::Pass
        );
        let mapping = map_images(&fixture.firmware, fixture.pit.as_ref().unwrap());
        let mut partitions: Vec<_> = mapping.planned.iter().map(|p| &p.partition).collect();
        partitions.sort();
        assert_eq!(partitions, ["RECOVERY", "VBMETA"]);

        // The same file is not a second one, and another recovery is.
        assert_eq!(fixture.firmware.slots.len(), 2);
        fixture.firmware.place(recovery());
        assert!(fixture.firmware.duplicates.is_empty());
        let other = save("TWRP.img", &ramdisk::build_for_tests("a=b", true));
        fixture.firmware.place(other);
        assert_eq!(fixture.firmware.duplicates.len(), 1);
        assert_eq!(fixture.firmware.slots.len(), 2);
    }

    // The package that owns the slot takes it back.
    let modem = stock.slots[&Slot::Cp].clone();
    fixture.firmware = FirmwareSet::new();
    fixture.firmware.assign(Slot::Cp, vbmeta());
    fixture.firmware.place(modem);
    assert_eq!(fixture.firmware.slots.len(), 1);
    assert!(fixture.firmware.stock(Slot::Cp).is_some());
    assert_eq!(fixture.firmware.duplicates[0].0, Slot::Ap);

    // Next to a firmware the user has to choose the slot.
    let mut both = stock;
    both.place(vbmeta());
    assert_eq!(both.duplicates.len(), 1);
    both.assign(Slot::UserData, vbmeta());
    assert!(both.duplicates.is_empty());
    fixture.firmware = both;
    let report = fixture.report();
    assert!(report.verdict.allows_flash(), "{:#?}", report.reasons());
}

#[test]
fn a_custom_image_asks_for_attention_and_is_not_blocked() {
    for name in ["recovery.img", "vbmeta.img"] {
        let mut fixture = single_image(name).with(DeviceFact::BootloaderLock, "unlocked");
        assert!(fixture.firmware.is_custom_image(), "{name}");
        let report = fixture.report();
        assert_eq!(report.verdict, Verdict::Attention, "{:#?}", report.checks);
        assert_eq!(report.exception, None);
        // In Download Mode the device may not say what it is.
        fixture.device.facts.clear();
        let report = fixture.report();
        assert_eq!(report.verdict, Verdict::Attention, "{:#?}", report.checks);
        // Modified systems say "locked" on unlocked devices, so it only warns.
        let locked = single_image(name).with(DeviceFact::BootloaderLock, "locked");
        let report = locked.report();
        assert_eq!(report.verdict, Verdict::Attention, "{:#?}", report.checks);
        let check = report.get(CheckId::Signature).unwrap();
        assert_eq!(check.outcome, Outcome::Attention);
        assert_eq!(check.code, Some(ErrorCode::DevLocked));
    }
}

/// A vbmeta of the firmware with revision 3, as Samsung made it or patched to
/// skip the checks, on a device with revision 4.
fn older_vbmeta(patched: bool, signer: bool) -> Fixture {
    let print = format!("rustodin/simdevxx/simdev:14/UP1A.000000.000/{VERSION}:user/release-keys");
    let mut data = avb::build_for_tests(&[("com.android.build.system.fingerprint", &print)]);
    if patched {
        data[123] = 3;
    }
    if signer {
        let mut block = [0u8; 512];
        for (at, text) in [(0, "SignerVer02"), (32, VERSION), (80, MODEL), (144, "usr")] {
            block[at..at + text.len()].copy_from_slice(text.as_bytes());
        }
        data.extend(block);
    }
    let mut fixture = Fixture::new().with(DeviceFact::BootloaderRevision, "4");
    let path = fixture.dir.path().join("vbmeta.img");
    std::fs::write(&path, data).unwrap();
    fixture.firmware = FirmwareSet::new();
    let package = Package::analyze(&path, Job::quiet()).unwrap();
    fixture.firmware.place(package);
    fixture
}

fn only_package(fixture: &Fixture) -> Package {
    let (_, package) = fixture.firmware.packages().next().unwrap();
    package.clone()
}

#[test]
fn an_older_version_in_a_custom_image_may_be_a_false_positive() {
    let explained = |fixture: &Fixture| {
        let report = fixture.report();
        assert_eq!(report.verdict, Verdict::Incompatible);
        let check = report.get(CheckId::Bootloader).unwrap();
        assert_eq!(check.code, Some(ErrorCode::FwBootOlder));
        (check.key.clone(), report.exception)
    };
    let custom = || {
        (
            "check.bootloader.fail_image".to_owned(),
            Some(Exception::CustomImage),
        )
    };
    let stock = || ("check.bootloader.fail".to_owned(), None);
    assert_eq!(explained(&older_vbmeta(true, false)), custom());
    // A patched one usually keeps the block of the original.
    assert_eq!(explained(&older_vbmeta(true, true)), custom());
    assert_eq!(explained(&older_vbmeta(false, true)), stock());

    // Together with a recovery, both have to be custom.
    for (signed, expected) in [(false, custom()), (true, stock())] {
        let mut both = older_vbmeta(true, true);
        let recovery = only_package(&single_image("recovery.img"));
        both.firmware.place(Package {
            signed: Some(signed),
            ..recovery
        });
        assert_eq!(both.firmware.packages().count(), 2);
        assert_eq!(explained(&both), expected, "signed {signed}");
    }

    // The whole firmware with the same version stays blocked.
    let firmware = Fixture::new().with(DeviceFact::BootloaderRevision, "4");
    assert_eq!(explained(&firmware), stock());
}

#[test]
fn what_is_certain_about_a_custom_image_stays_blocked() {
    let refused = |fixture: &Fixture| {
        let report = fixture.report();
        assert!(!report.verdict.allows_flash());
        assert_eq!(report.exception, None, "{:#?}", report.reasons());
    };
    let custom = || older_vbmeta(true, true);
    let with_package = |package: Package| {
        let mut fixture = custom();
        fixture.firmware = FirmwareSet::new();
        fixture.firmware.place(package);
        fixture
    };
    refused(&Fixture {
        pit: None,
        ..custom()
    });
    let mut unmapped = custom();
    let entries = &mut unmapped.pit.as_mut().unwrap().entries;
    entries.retain(|e| e.name != "VBMETA");
    refused(&unmapped);
    let mut large = only_package(&custom());
    large.images[0].image_len = Some(1 << 20);
    refused(&with_package(large));
    for integrity in [
        Integrity::NotChecked,
        Integrity::Mismatch {
            expected: "a".into(),
            actual: "b".into(),
        },
    ] {
        let package = only_package(&custom());
        refused(&with_package(Package {
            integrity,
            ..package
        }));
    }
}

/// A recovery with the codename of its device, on a Galaxy S20 FE.
fn recovery_for(codename: &str, model: &str) -> Fixture {
    let mut fixture = Fixture::new().with(DeviceFact::Model, "SM-G780G");
    let path = fixture.dir.path().join("recovery.img");
    let image = ramdisk::build_for_tests(&format!("ro.product.device={codename}\n"), true);
    std::fs::write(&path, image).unwrap();
    fixture.firmware = FirmwareSet::new();
    let package = Package::analyze(&path, Job::quiet()).unwrap();
    fixture.firmware.place(package);
    fixture.with(DeviceFact::Model, model)
}

#[test]
fn an_image_for_another_phone_is_refused_for_good() {
    let report = recovery_for("r9q", "SM-G780G").report();
    let check = report.get(CheckId::Model).unwrap();
    assert_eq!(check.outcome, Outcome::Fail);
    assert_eq!(check.code, Some(ErrorCode::FwOtherDevice));
    assert_eq!(report.exception, None);
    let right = recovery_for("r8q", "SM-G780G");
    assert_eq!(right.outcome(CheckId::Model), Outcome::Pass);
    let typed = Fixture {
        identity: DeviceIdentity::Manual,
        ..right
    };
    assert_eq!(typed.outcome(CheckId::Model), Outcome::Attention);
}

#[test]
fn an_unknown_device_is_never_compatible() {
    let mut fixture = Fixture::new();
    fixture.device.facts.clear();
    assert_eq!(fixture.report().verdict, Verdict::NotVerified);
    let report = evaluate(&Context {
        device: None,
        identity: DeviceIdentity::Reported,
        device_pit: None,
        firmware: &fixture.firmware,
    });
    assert_eq!(report.verdict, Verdict::NotVerified);
}

#[test]
fn a_device_typed_by_hand_needs_attention() {
    for identity in [DeviceIdentity::Manual, DeviceIdentity::CarriedOver] {
        let fixture = Fixture {
            identity,
            ..Fixture::new()
        };
        assert_eq!(fixture.report().verdict, Verdict::Attention);
    }
}

#[test]
fn the_bootloader_can_only_go_forward() {
    let cases = [
        ("2", Outcome::Attention),
        ("3", Outcome::Pass),
        ("4", Outcome::Fail),
    ];
    for (installed, expected) in cases {
        let fixture = Fixture::new().with(DeviceFact::BootloaderRevision, installed);
        assert_eq!(
            fixture.outcome(CheckId::Bootloader),
            expected,
            "installed {installed}"
        );
    }
    let mut unknown = Fixture::new();
    unknown.device.facts.remove(&DeviceFact::BootloaderRevision);
    assert_eq!(
        unknown.outcome(CheckId::Bootloader),
        Outcome::Pass,
        "falls back to the version string"
    );
    unknown.device.facts.remove(&DeviceFact::Bootloader);
    assert_eq!(unknown.report().verdict, Verdict::NotVerified);
}

#[test]
fn damaged_and_unchecked_files_are_not_accepted() {
    let mut fixture = Fixture::new();
    let samples = write_samples(fixture.dir.path(), true).unwrap();
    fixture.firmware.assign(
        Slot::Ap,
        Package::analyze(&samples.ap, Job::quiet()).unwrap(),
    );
    let report = fixture.report();
    assert_eq!(report.verdict, Verdict::Incompatible);
    assert_eq!(
        report.get(CheckId::Integrity).unwrap().code,
        Some(ErrorCode::FwChecksum)
    );

    fixture
        .firmware
        .assign(Slot::Ap, Package::inspect(&samples.ap).unwrap());
    assert_eq!(fixture.report().verdict, Verdict::NotVerified);
}

#[test]
fn without_a_partition_table_there_is_no_green_light() {
    let fixture = Fixture {
        pit: None,
        ..Fixture::new()
    };
    assert_eq!(fixture.report().verdict, Verdict::NotVerified);
}

#[test]
fn an_image_without_a_home_blocks() {
    let mut fixture = Fixture::new();
    fixture
        .pit
        .as_mut()
        .unwrap()
        .entries
        .retain(|e| e.name != "RECOVERY");
    let report = fixture.report();
    assert_eq!(report.verdict, Verdict::Incompatible);
    let check = report.get(CheckId::Partitions).unwrap();
    assert_eq!(check.code, Some(ErrorCode::PitUnmapped));
    assert!(check.explanation(Lang::EnUs).contains("recovery.img"));
}

#[test]
fn an_image_that_cannot_fit_blocks() {
    let mut fixture = Fixture::new();
    fixture
        .pit
        .as_mut()
        .unwrap()
        .entries
        .iter_mut()
        .find(|e| e.name == "BOOT")
        .unwrap()
        .block_count = 8;
    let report = fixture.report();
    assert_eq!(
        report.get(CheckId::Partitions).unwrap().code,
        Some(ErrorCode::PitTooLarge)
    );
}

#[test]
fn erasing_data_is_announced() {
    let mut fixture = Fixture::new();
    let samples = write_samples(fixture.dir.path(), false).unwrap();
    fixture.firmware.assign(
        Slot::Csc,
        Package::analyze(&samples.csc, Job::quiet()).unwrap(),
    );
    let report = fixture.report();
    assert_eq!(report.verdict, Verdict::Attention);
    assert_eq!(
        report.get(CheckId::UserData).unwrap().code,
        Some(ErrorCode::FwData)
    );
}

#[test]
fn a_package_in_the_wrong_slot_blocks() {
    let mut fixture = Fixture::new();
    let bl = fixture.firmware.slots[&Slot::Bl].clone();
    fixture.firmware.assign(Slot::Cp, bl);
    assert_eq!(fixture.outcome(CheckId::Contents), Outcome::Fail);
}

#[test]
fn smaller_concerns_only_ask_for_attention() {
    let cases = [
        (DeviceFact::AndroidVersion, "15", CheckId::Android),
        (
            DeviceFact::SecurityPatch,
            "2024-05-01",
            CheckId::SecurityPatch,
        ),
        (DeviceFact::Csc, "ZTO/ZTO", CheckId::Region),
        (DeviceFact::BatteryLevel, "20%", CheckId::Battery),
    ];
    for (fact, value, id) in cases {
        let fixture = Fixture::new().with(fact, value);
        assert_eq!(fixture.outcome(id), Outcome::Attention, "{id:?}");
        assert_eq!(fixture.report().verdict, Verdict::Attention);
    }
}

/// In Download Mode a device names its region and not the group of it.
#[test]
fn one_region_cannot_be_compared_with_a_group() {
    let outcome = |csc: &str| {
        Fixture::new()
            .with(DeviceFact::Csc, csc)
            .outcome(CheckId::Region)
    };
    assert_eq!(outcome("EUX"), Outcome::Unknown);
    assert_eq!(outcome("OXM"), Outcome::Pass);
    assert_eq!(outcome("EUX/OXM"), Outcome::Pass);
    assert_eq!(outcome("ATT/OYN"), Outcome::Attention);
    let report = Fixture::new().with(DeviceFact::Csc, "EUX").report();
    assert_eq!(report.verdict, Verdict::Attention);
}

/// An SM-G781B has two partitions called `XBL`, one in each boot area.
#[test]
fn the_second_copy_of_a_partition_is_named_and_not_written() {
    let mut fixture = Fixture::new();
    let detail = |fixture: &Fixture| {
        let report = fixture.report();
        let check = report.get(CheckId::Partitions).unwrap();
        (check.outcome, check.key.clone())
    };
    let before = detail(&fixture);

    let pit = fixture.pit.as_mut().unwrap();
    for entry in &mut pit.entries {
        entry.device_type = 8;
    }
    let mut copy = pit.entries[0].clone();
    copy.id = 90;
    copy.file_offset = 1;
    let (name, id) = (copy.name.clone(), pit.entries[0].id);
    pit.entries.push(copy);
    let after = detail(&fixture);
    assert_eq!((before.0, after.0), (Outcome::Pass, Outcome::Pass));
    assert_ne!(before.1, after.1);

    let mapping = map_images(&fixture.firmware, fixture.pit.as_ref().unwrap());
    assert_eq!(mapping.copies, [name.as_str()]);
    assert!(mapping.planned.iter().any(|p| p.partition_id == id));
    assert!(mapping.planned.iter().all(|p| p.partition_id != 90));

    let pit = fixture.pit.as_mut().unwrap();
    pit.entries.last_mut().unwrap().block_count += 1;
    assert_eq!(detail(&fixture).0, Outcome::Fail, "not an exact copy");
}

#[test]
fn images_are_planned_in_flashing_order() {
    let fixture = Fixture::new();
    let mapping = map_images(&fixture.firmware, &partition_table());
    assert!(mapping.is_clean());
    let slots: Vec<Slot> = mapping.planned.iter().map(|p| p.slot).collect();
    assert!(slots.is_sorted());
    assert_eq!(mapping.conflicts, ["VBMETA"], "BL and AP both carry vbmeta");
}

#[test]
fn no_firmware_means_no_opinion() {
    let report = evaluate(&Context {
        device: Some(&profile(Scenario::Success)),
        identity: DeviceIdentity::Reported,
        device_pit: None,
        firmware: &FirmwareSet::new(),
    });
    assert_eq!(report.verdict, Verdict::NotVerified);
    assert!(report.checks.is_empty());
}

#[test]
fn every_explanation_exists_and_is_complete() {
    let mut reports = vec![Fixture::new().report()];
    reports.push(
        Fixture {
            pit: None,
            identity: DeviceIdentity::Manual,
            ..Fixture::new()
        }
        .report(),
    );
    reports.push(Fixture::new().with(DeviceFact::Model, "SM-T000Y").report());
    for name in ["vbmeta-r8q.img", "vbmeta-r9q.img", "vbmeta.img"] {
        reports.push(
            single_image(name)
                .with(DeviceFact::Model, "SM-G780G")
                .report(),
        );
    }
    for codename in ["r8q", "r9q"] {
        reports.push(recovery_for(codename, "SM-G780G").report());
    }
    // One of the names of the Galaxy S7, on another one.
    reports.push(recovery_for("heroqltetmo", "SM-G930A").report());
    let mut image = single_image("vbmeta.img");
    reports.push(image.report());
    image.device.facts.clear();
    reports.push(image.report());
    reports.push(
        Fixture::new()
            .with(DeviceFact::Csc, "ZTO")
            .with(DeviceFact::BatteryLevel, "5")
            .report(),
    );
    for lang in Lang::ALL {
        for check in reports.iter().flat_map(|r| &r.checks) {
            assert!(lang.has(check.id.title_key()), "{}", check.id.title_key());
            assert!(lang.has(&check.key), "{}", check.key);
            let text = check.explanation(lang);
            assert!(!text.contains('{'), "unfilled placeholder: {text}");
        }
    }
    let used = |key: &str| reports.iter().flat_map(|r| &r.checks).any(|c| c.key == key);
    for variant in [
        "other_device",
        "image_matches",
        "image_named",
        "image_variant",
    ] {
        assert!(used(&format!("check.model.{variant}")), "{variant}");
    }
    assert!(used("check.model.image_doubtful") && used("check.model.image"));
}
