#![allow(clippy::unwrap_used)]

use rustodin_core::{Confidence, DeviceFact, DeviceProfile, Lang, Slot, Source};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::{FirmwareSet, Job, Package};
use rustodin_pit::Pit;
use rustodin_simulator::{Scenario, partition_table, profile, write_samples};
use rustodin_validator::{
    CheckId, Context, DeviceIdentity, Outcome, Report, Verdict, evaluate, map_images,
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
}
