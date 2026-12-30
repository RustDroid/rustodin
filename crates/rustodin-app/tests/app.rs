//! Whole operations, as the interface and the command line run them.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use rustodin_app::{App, Event, FlashOptions, Found, StepOutcome};
use rustodin_core::{AppState, DeviceFact, Lang, Slot};
use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode};
use rustodin_firmware::avb;
use rustodin_logging::LogHub;
use rustodin_simulator::{Scenario, SimulatedDevice, UNIT, write_samples};
use rustodin_storage::{Operation, OperationResult, Paths, Settings, Storage};
use rustodin_usb::OtherPhone;
use rustodin_validator::{Exception, Verdict};
use tempfile::TempDir;

type Events = Arc<Mutex<Vec<Event>>>;

const GO: FlashOptions = FlashOptions {
    auto_reboot: true,
    confirmed: true,
    accept_risk: false,
};

/// The user read the warnings and goes on in spite of the analysis.
const ACCEPT: FlashOptions = FlashOptions {
    accept_risk: true,
    ..GO
};

fn app() -> (TempDir, App, Events) {
    let dir = tempfile::tempdir().unwrap();
    let storage = Storage::new(Paths::at(dir.path().join("data")));
    let events = Events::default();
    let sink = Arc::clone(&events);
    let app = App::new(
        storage,
        LogHub::default(),
        Box::new(move |e| sink.lock().unwrap().push(e)),
    );
    (dir, app, events)
}

fn loaded(scenario: Scenario) -> (TempDir, App, Events, SimulatedDevice) {
    let (dir, mut app, events) = app();
    let corrupt = scenario == Scenario::CorruptFile;
    let samples = write_samples(&dir.path().join("fw"), corrupt).unwrap();
    let paths: Vec<_> = samples
        .default_choice()
        .iter()
        .map(|p| p.to_path_buf())
        .collect();
    let device = SimulatedDevice::new(scenario);
    app.enter_simulator(scenario, device.clone());
    app.load(&paths);
    (dir, app, events, device)
}

fn states(app: &App) -> AppState {
    app.state()
}

#[test]
fn a_simulated_flash_from_start_to_finish() {
    let (_dir, mut app, events, device) = loaded(Scenario::Success);
    assert_eq!(
        states(&app),
        AppState::Connected,
        "loading never starts anything"
    );
    assert_eq!(device.image_bytes(), 0);
    let report = app.flash(GO).unwrap();
    assert!(report.success, "{:?}", report.problem);
    assert_eq!(report.operation, Operation::SimulatedFlash);
    assert_eq!(app.state(), AppState::Completed);
    assert!(device.written().values().all(|w| w.complete));
    // Either the computer was kept awake or the user was told that it was not.
    let asked = |key: &str| app.log().view().records.iter().any(|r| r.key == key);
    assert!(asked("log.awake") != asked("log.awake_failed"));

    let events = events.lock().unwrap();
    let seen: Vec<AppState> = events
        .iter()
        .filter_map(|e| {
            if let Event::Changed(s) = e {
                Some(s.state)
            } else {
                None
            }
        })
        .collect();
    for state in [
        AppState::Validating,
        AppState::Ready,
        AppState::Preparing,
        AppState::Flashing,
        AppState::Verifying,
    ] {
        assert!(seen.contains(&state), "{state:?} was never shown");
    }
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Finished(r) if r.success))
    );
    let history = app.storage().history();
    assert_eq!(history[0].operation, Operation::SimulatedFlash);
    assert_eq!(history[0].result, OperationResult::Success);
}

#[test]
fn analysis_reads_the_partition_table_and_nothing_else() {
    let (_dir, mut app, _, device) = loaded(Scenario::Success);
    assert_eq!(
        app.analyze(),
        Some(Verdict::NotVerified),
        "no partition table yet"
    );
    let verdict = app.analyze_with_device();
    assert!(
        verdict.is_some_and(Verdict::allows_flash),
        "{:#?}",
        app.snapshot().report
    );
    assert_eq!(device.image_bytes(), 0);
}

#[test]
fn a_dry_run_never_writes() {
    let (_dir, mut app, _, device) = loaded(Scenario::Success);
    let report = app.dry_run().unwrap();
    assert!(report.success, "{report:#?}");
    assert_eq!(device.image_bytes(), 0);
    assert!(device.written().is_empty());
    assert!(app.snapshot().rehearsed);
    assert!(
        report
            .steps
            .iter()
            .any(|s| s.outcome == StepOutcome::NeedsHardware)
    );
    // The session stays open, so the flash can follow without a restart.
    assert!(app.flash(GO).unwrap().success);
}

#[test]
fn a_dry_run_without_a_device_says_what_is_missing() {
    let (dir, mut app, _) = app();
    let samples = write_samples(&dir.path().join("fw"), false).unwrap();
    app.load(&[samples.ap.clone(), samples.csc.clone()]);
    let report = app.dry_run().unwrap();
    let keys: Vec<&str> = report.steps.iter().map(|s| s.key.as_str()).collect();
    assert!(
        keys.contains(&"step.no_device") && keys.contains(&"step.partitions_firmware"),
        "{keys:?}"
    );
    app.clear_slot(Slot::Csc);
    let report = app.dry_run().unwrap();
    assert!(report.steps.iter().any(|s| s.key == "step.no_pit"));
    assert!(report.steps.iter().any(|s| s.key == "step.images"));
    assert!(report.bytes > 1024 * 1024, "what was read is counted");
}

#[test]
fn incompatible_firmware_is_blocked_before_contact() {
    let (_dir, mut app, events, device) = loaded(Scenario::IncompatibleFirmware);
    assert_eq!(app.analyze(), Some(Verdict::Incompatible));
    assert_eq!(app.flash_blocker(), Some(ErrorCode::SecBlocked));
    assert!(app.flash(GO).is_none());
    assert_eq!(device.image_bytes(), 0);
    let events = events.lock().unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Problem(d) if d.code == ErrorCode::SecBlocked))
    );
}

#[test]
fn an_official_firmware_for_another_model_needs_an_explicit_yes() {
    let (_dir, mut app, events, device) = loaded(Scenario::IncompatibleFirmware);
    assert_eq!(app.analyze_with_device(), Some(Verdict::Incompatible));
    let exception = app.snapshot().report.unwrap().exception;
    assert_eq!(exception, Some(Exception::UnrecognizedFirmware));
    assert!(app.flash(GO).is_none(), "nothing was accepted");

    let report = app.flash(ACCEPT).unwrap();
    assert!(report.success, "{:?}", report.problem);
    let written = device.written();
    assert!(!written.is_empty() && written.values().all(|w| w.complete));
    let history = app.storage().history();
    assert!(history[0].unrecognized);
    let logged = app.log().view().records;
    assert!(logged.iter().any(|r| r.key == "log.unrecognized"));
    drop(events);
    // It was accepted once, not forever.
    assert!(app.flash(GO).is_none());
}

#[test]
fn a_false_positive_about_a_custom_image_needs_an_explicit_yes() {
    let (dir, mut app, _) = app();
    let device = SimulatedDevice::new(Scenario::UnlockedBootloader);
    app.enter_simulator(Scenario::UnlockedBootloader, device.clone());
    // Patched, from a firmware with an older bootloader than the device.
    let print = "rustodin/simdevxx/simdev:14/UP1A.000000.000/T000XXXU2AWA1:user/release-keys";
    let mut data = avb::build_for_tests(&[("com.android.build.system.fingerprint", print)]);
    data[123] = 3;
    let path = dir.path().join("vbmeta.img");
    std::fs::write(&path, data).unwrap();
    app.load(&[path]);
    assert_eq!(app.analyze_with_device(), Some(Verdict::Incompatible));
    let exception = app.snapshot().report.unwrap().exception;
    assert_eq!(exception, Some(Exception::CustomImage));
    assert!(app.flash(GO).is_none(), "nothing was accepted");
    assert_eq!(device.image_bytes(), 0);

    let report = app.flash(ACCEPT).unwrap();
    assert!(report.success, "{:?}", report.problem);
    let written = device.written();
    assert_eq!(written.keys().collect::<Vec<_>>(), ["VBMETA"]);
    assert!(app.storage().history()[0].unrecognized);
    let logged = app.log().view().records;
    assert!(logged.iter().any(|r| r.key == "log.false_positive"));
    assert!(app.flash(GO).is_none(), "it was accepted once, not forever");
}

#[test]
fn accepting_the_risk_does_not_lift_any_other_block() {
    let (_dir, mut app, _, device) = loaded(Scenario::CorruptFile);
    assert!(app.flash(ACCEPT).is_none(), "damaged file");
    assert_eq!(device.image_bytes(), 0);

    let (dir, mut app, _) = self::app();
    let samples = write_samples(&dir.path().join("fw"), false).unwrap();
    app.load(&[samples.ap]);
    assert!(app.flash(ACCEPT).is_none(), "no device");
    assert_eq!(app.flash_blocker(), Some(ErrorCode::DevMode));
}

#[test]
fn a_phone_of_another_brand_is_named_and_left_alone() {
    let (_dir, mut app, events) = app();
    let found = Found {
        others: vec![OtherPhone {
            brand: "Xiaomi".into(),
            vendor: 0x2717,
            product: 0xFF48,
        }],
        ..Found::default()
    };
    app.observe(&found);
    app.observe(&found);
    let snapshot = app.snapshot();
    assert_eq!(snapshot.other_brand.as_deref(), Some("Xiaomi"));
    assert!(snapshot.device.is_none());
    let said = |e: &&Event| matches!(e, Event::Problem(d) if d.code == ErrorCode::DevOtherBrand);
    assert_eq!(events.lock().unwrap().iter().filter(said).count(), 1);
    app.observe(&Found::default());
    assert_eq!(app.snapshot().other_brand, None);
}

#[test]
fn a_known_model_gets_its_name() {
    let (_dir, mut app, _) = app();
    let text = |app: &App, fact| {
        let device = app.snapshot().device.unwrap();
        device.text(fact).map(str::to_owned)
    };
    assert!(app.set_manual_model("SM-S918B"));
    let name = text(&app, DeviceFact::MarketingName);
    assert_eq!(name.as_deref(), Some("Galaxy S23 Ultra"));
    // The name of the first one does not stay with the next.
    assert!(app.set_manual_model("SM-Z999Z"));
    assert_eq!(text(&app, DeviceFact::MarketingName), None);
}

#[test]
fn a_damaged_file_is_blocked_before_contact() {
    let (_dir, mut app, events, device) = loaded(Scenario::CorruptFile);
    assert!(app.flash(GO).is_none());
    assert_eq!(device.image_bytes(), 0);
    let codes: Vec<ErrorCode> = problems(&events).iter().map(|d| d.code).collect();
    assert_eq!(codes, [ErrorCode::FwChecksum], "said once");
}

fn problems(events: &Events) -> Vec<Diagnosis> {
    let events = events.lock().unwrap();
    let problems = events.iter().filter_map(|event| match event {
        Event::Problem(diagnosis) => Some(diagnosis.clone()),
        _ => None,
    });
    problems.collect()
}

#[test]
fn a_refusal_says_why() {
    let (_dir, mut app, events, device) = loaded(Scenario::IncompatibleFirmware);
    // Before the analysis, and when it is already known.
    for _ in 0..2 {
        assert!(app.flash(GO).is_none());
        let last = problems(&events).pop().unwrap();
        assert_eq!(last.code, ErrorCode::SecBlocked);
        let why = last.context.iter().find(|(key, _)| key == "context.reason");
        assert!(
            why.is_some_and(|(_, text)| text.contains("SM-T000Y")),
            "{last:?}"
        );
    }
    let report = app.dry_run().unwrap();
    assert!(
        report
            .steps
            .iter()
            .any(|s| s.key.starts_with("check.model."))
    );
    assert_eq!(device.image_bytes(), 0);
}

fn text_of(app: &App, key: &str) -> &'static str {
    app.settings().lang().t(key)
}

#[test]
fn an_interrupted_write_requires_recovery_and_is_not_hidden() {
    for scenario in [
        Scenario::Disconnect,
        Scenario::Timeout,
        Scenario::TransferError,
        Scenario::VerificationFailure,
    ] {
        let (_dir, mut app, _, device) = loaded(scenario);
        let report = app.flash(GO).unwrap();
        assert!(!report.success, "{scenario:?}");
        assert_eq!(app.state(), AppState::RecoveryRequired);
        let problem = report.problem.unwrap();
        assert!(matches!(
            problem.condition,
            DeviceCondition::WriteStarted { .. }
        ));
        assert!(!device.rebooted());
        // What had already been sent is not hidden either.
        assert!(report.bytes > 0, "{scenario:?}");
        let history = app.storage().history();
        assert_eq!(history[0].code, Some(problem.code));
        assert_eq!(history[0].bytes, report.bytes);
        let text = app.support_report();
        assert!(text.contains(&format!(
            "FAIL {}",
            text_of(&app, "operation.simulated_flash")
        )));
        // The program is still usable afterwards.
        assert!(app.analyze().is_some());
    }
}

#[test]
fn hardware_stays_locked_by_default() {
    let (dir, mut app, _) = app();
    let samples = write_samples(&dir.path().join("fw"), false).unwrap();
    app.load(&[samples.ap]);
    assert_eq!(app.flash_blocker(), Some(ErrorCode::DevMode));
    assert!(app.flash(GO).is_none());
    assert!(!app.settings().hardware_flash);
}

#[test]
fn a_typed_model_never_replaces_a_reported_one() {
    let (_dir, mut app, _, _) = loaded(Scenario::Success);
    assert!(!app.set_manual_model("SM-S918B"));
    let (_dir, mut app, _) = self::app();
    assert!(!app.set_manual_model("Galaxy S23"));
    assert!(app.set_manual_model("s918b"));
    assert!(
        app.set_manual_model("SM-S911B"),
        "the user may correct a typo"
    );
    let snapshot = app.snapshot();
    assert_eq!(
        snapshot.device.unwrap().text(DeviceFact::Model),
        Some("SM-S911B")
    );
}

#[test]
fn leaving_the_simulator_forgets_the_simulated_device() {
    let (_dir, mut app, _, _) = loaded(Scenario::Success);
    app.leave_simulator();
    let snapshot = app.snapshot();
    assert!(snapshot.device.is_none() && snapshot.simulator.is_none());
    assert_eq!(snapshot.state, AppState::Disconnected);
}

#[test]
fn a_folder_fills_every_slot_and_reset_clears_them() {
    let (dir, mut app, _) = app();
    write_samples(&dir.path().join("fw"), false).unwrap();
    app.load(&[dir.path().join("fw")]);
    let snapshot = app.snapshot();
    for slot in [Slot::Bl, Slot::Ap, Slot::Cp, Slot::Csc] {
        assert!(snapshot.slot(slot).is_some(), "{slot}");
    }
    assert_eq!(app.library().entries.len(), 5);
    app.reset();
    assert!(app.snapshot().firmware.is_empty() && app.snapshot().report.is_none());
}

#[test]
fn settings_changes_are_saved() {
    let (_dir, mut app, _) = app();
    app.update_settings(Settings {
        advanced: true,
        ..Settings::default()
    });
    assert!(app.storage().settings().0.advanced);
}

#[test]
fn the_technical_log_does_not_tell_which_unit_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let storage = Storage::new(Paths::at(dir.path().join("data")));
    let log = LogHub::default();
    let mut app = App::new(storage, log.clone(), Box::new(|_| {}));
    app.adjust(|settings| settings.technical_log = true);
    let device = SimulatedDevice::new(Scenario::Success);
    app.enter_simulator(Scenario::Success, device);
    app.query_download_info();
    assert!(app.read_pit());

    let records = log.view().records;
    let count = |key: &str| records.iter().filter(|r| r.key == key).count();
    assert_eq!(count("log.received_private"), 1);
    assert!(count("log.received") > 1, "the replies are still there");
    let bytes = format!("{:02x?}", &UNIT.as_bytes()[..4]);
    let bytes = bytes.trim_matches(['[', ']']);
    for record in &records {
        let line = record.line(Lang::EnUs, true);
        assert!(!line.contains(UNIT) && !line.contains(bytes), "{line}");
    }
}

#[test]
fn both_reports_can_be_saved_on_their_own() {
    let (dir, mut app, _, _) = loaded(Scenario::IncompatibleFirmware);
    app.adjust(|settings| settings.language = Some(Lang::EnUs));
    let file = dir.path().join("report.txt");
    app.analyze_with_device();

    assert!(app.save_compatibility(&file));
    let text = std::fs::read_to_string(&file).unwrap();
    for part in [
        "Compatibility report",
        "SM-T000Y",
        "[X] ",
        "[OK] ",
        "AP: AP_",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }

    assert!(app.save_comparison(&file));
    let text = std::fs::read_to_string(&file).unwrap();
    for part in ["Comparison", "Simulated device", "Model: Different"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    let serial = app
        .snapshot()
        .device
        .as_ref()
        .unwrap()
        .text(DeviceFact::Serial)
        .unwrap()
        .to_owned();
    assert!(!text.contains(&serial));

    assert!(!app.save_comparison(dir.path()), "a folder is not a file");
    app.reset();
    assert!(!app.save_compatibility(&file), "nothing was analyzed");
}
