//! A sideload from the chosen file to the logs, against a stand-in for the ADB
//! server and for the recovery behind it.

#![allow(clippy::unwrap_used)]

mod phone;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use phone::{Phone, SERIAL, Shared, connect, lock, package};
use rustodin_adb::AdbError;
use rustodin_app::{App, Event, Found, SideloadBlocker, StepOutcome, scan_devices};
use rustodin_core::{AppState, ConnectionMode, DeviceFact};
use rustodin_diagnostics::{DeviceCondition, ErrorCode};
use rustodin_logging::LogHub;
use rustodin_storage::{Operation, OperationResult, Paths, Settings, Storage};
use rustodin_usb::{UsbDevice, UsbMode};
use tempfile::TempDir;

type Events = Arc<Mutex<Vec<Event>>>;

fn app(phone: Phone) -> (TempDir, App, Shared, Events) {
    let dir = tempfile::tempdir().unwrap();
    let (client, phone) = connect(phone);
    let events = Events::default();
    let sink = Arc::clone(&events);
    let mut app = App::new(
        Storage::new(Paths::at(dir.path().join("data"))),
        LogHub::default(),
        Box::new(move |e| sink.lock().unwrap().push(e)),
    )
    .with_adb(client);
    look(&mut app);
    (dir, app, phone, events)
}

/// Sees only the stand-in, whatever is connected to this computer.
fn look(app: &mut App) {
    let mut found = scan_devices(&app.adb());
    found.usb.clear();
    found.others.clear();
    app.observe(&found);
}

#[test]
fn from_android_to_the_logs_without_another_step() {
    let (dir, mut app, phone, events) = app(Phone {
        state: "device",
        says: "I:serial R5CT1234XYZ\nI:Updater process ended with RC=0\n",
        ..Phone::default()
    });
    let device = app.snapshot().device.unwrap();
    assert_eq!(device.mode, ConnectionMode::AndroidAdb);
    assert_eq!(device.model().unwrap().as_str(), "SM-G780G");

    let path = package(dir.path(), "r8q");
    app.choose_sideload(&path);
    assert_eq!(app.snapshot().sideload_blocker(), None);
    assert_eq!(lock(&phone).state, "device", "choosing starts nothing");

    let report = app.sideload(true).unwrap();
    assert!(report.success && report.confirmed, "{report:#?}");
    assert_eq!(app.state(), AppState::Completed);
    assert_eq!(lock(&phone).received, std::fs::read(&path).unwrap());

    // The logs are kept, without the serial number.
    let folder = report.logs.unwrap();
    let log = std::fs::read_to_string(folder.join("recovery.log")).unwrap();
    assert!(log.contains("RC=0") && !log.contains(SERIAL), "{log}");
    assert!(folder.join("rustodin.txt").is_file());
    let history = app.storage().history();
    assert_eq!(history[0].operation, Operation::Sideload);
    assert_eq!(history[0].result, OperationResult::Success);
    assert_eq!(
        history[0].files,
        [("ZIP".to_owned(), "update.zip".to_owned())]
    );

    let events = events.lock().unwrap();
    let states: Vec<AppState> = events
        .iter()
        .filter_map(|e| match e {
            Event::Changed(s) => Some(s.state),
            _ => None,
        })
        .collect();
    for state in [
        AppState::Waiting,
        AppState::Preparing,
        AppState::Flashing,
        AppState::Verifying,
    ] {
        assert!(states.contains(&state), "{state:?} was never shown");
    }
    let progress = events.iter().rev().find_map(|e| match e {
        Event::Progress(p) => Some(p),
        _ => None,
    });
    assert!(progress.unwrap().approximate);
}

#[test]
fn nothing_is_sent_without_a_confirmation() {
    let (dir, mut app, phone, _) = app(Phone {
        state: "sideload",
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    lock(&phone).requests.clear();
    assert!(app.sideload(false).is_none());
    assert!(lock(&phone).requests.is_empty());
    assert_eq!(app.state(), AppState::Connected);
}

#[test]
fn twrp_opens_its_own_sideload() {
    let (dir, mut app, phone, _) = app(Phone {
        state: "device",
        twrp: true,
        says: "I:Updater process ended with RC=0\nI:Install took 3 second(s).\n",
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    assert!(app.sideload(true).unwrap().confirmed);
    let requests = lock(&phone).requests.clone();
    assert!(requests.contains(&"shell:twrp sideload".to_owned()));

    // Again, from the recovery. What the log had before does not count.
    lock(&phone).says = "E:unknown error\nI:Install took 1 second(s).\n";
    lock(&phone).requests.clear();
    look(&mut app);
    let report = app.sideload(true).unwrap();
    assert!(report.success && !report.confirmed, "{report:#?}");
    let requests = lock(&phone).requests.clone();
    assert!(!requests.iter().any(|r| r.starts_with("reboot:")));
}

#[test]
fn an_old_android_goes_through_the_menu_of_the_recovery() {
    let (dir, mut app, phone, _) = app(Phone {
        state: "device",
        by_hand: true,
        stock: false,
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    app.sideload(true).unwrap();
    let requests = lock(&phone).requests.clone();
    let reboots: Vec<&String> = requests
        .iter()
        .filter(|r| r.starts_with("reboot:"))
        .collect();
    assert_eq!(reboots, ["reboot:sideload", "reboot:recovery"]);
}

#[test]
fn a_failure_in_the_log_is_a_failure() {
    let (dir, mut app, _, _) = app(Phone {
        state: "sideload",
        says: "Updater process ended with ERROR: 7\n",
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    let report = app.sideload(true).unwrap();
    assert!(!report.success);
    assert_eq!(report.problem.unwrap().code, ErrorCode::SideloadFailed);
    assert_eq!(app.state(), AppState::RecoveryRequired);
}

#[test]
fn a_silent_recovery_is_not_called_a_success() {
    let (dir, mut app, _, _) = app(Phone {
        state: "sideload",
        stock: true,
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    let report = app.sideload(true).unwrap();
    assert!(report.success && !report.confirmed);
    let outcome = |key: &str| {
        let step = report.steps.iter().find(|s| s.key == key);
        step.map(|s| s.outcome)
    };
    let attention = Some(StepOutcome::Attention);
    assert_eq!(outcome("step.sideload_unknown"), attention);
    assert_eq!(outcome("step.logs_unavailable"), attention);
}

#[test]
fn an_interrupted_package_asks_for_recovery() {
    let (dir, mut app, _, _) = app(Phone {
        state: "sideload",
        vanishes: true,
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    let problem = app.sideload(true).unwrap().problem.unwrap();
    assert_eq!(problem.code, ErrorCode::SideloadFailed);
    assert!(matches!(
        problem.condition,
        DeviceCondition::WriteStarted { .. }
    ));
    assert_eq!(app.state(), AppState::RecoveryRequired);
}

#[test]
fn a_package_for_another_device_is_refused() {
    let (dir, mut app, phone, events) = app(Phone {
        state: "sideload",
        ..Phone::default()
    });
    let path = package(dir.path(), "a72q");
    app.choose_sideload(&path);
    assert!(app.snapshot().sideload.is_none(), "not even kept");
    let said = |e: &Event| matches!(e, Event::Problem(d) if d.code == ErrorCode::FwOtherDevice);
    assert!(events.lock().unwrap().iter().any(said));

    // Chosen before the device was connected.
    app.observe(&Found::default());
    app.choose_sideload(&path);
    assert!(app.snapshot().sideload.is_some());
    look(&mut app);
    let blocker = app.snapshot().sideload_blocker();
    assert_eq!(blocker, Some(SideloadBlocker::OtherDevice));
    lock(&phone).requests.clear();
    assert!(app.sideload(true).is_none());
    assert!(lock(&phone).requests.is_empty());
}

#[test]
fn download_mode_turns_the_sideload_off() {
    let (dir, mut app, phone, _) = app(Phone {
        state: "device",
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    app.adjust(|s: &mut Settings| s.ask_download_mode = false);
    let mut found = scan_devices(&app.adb());
    found.others.clear();
    found.usb = vec![UsbDevice {
        vendor: 0x04E8,
        product: 0x685D,
        mode: UsbMode::Download,
        bus: "none".into(),
        address: 250,
        speed: None,
        adb: None,
        name: None,
        serial: None,
    }];
    app.observe(&found);
    let blocker = app.snapshot().sideload_blocker();
    assert_eq!(blocker, Some(SideloadBlocker::DownloadMode));
    lock(&phone).requests.clear();
    assert!(app.sideload(true).is_none());
    assert!(lock(&phone).requests.is_empty());
}

#[test]
fn a_recovery_says_what_it_waits_for() {
    let (dir, mut app, _, _) = app(Phone {
        state: "recovery",
        twrp: true,
        ..Phone::default()
    });
    app.choose_sideload(&package(dir.path(), "r8q"));
    // The recovery of the r8q, waiting for a package.
    let recovery = UsbDevice {
        vendor: 0x04E8,
        product: 0xD001,
        mode: UsbMode::Running,
        bus: "none".into(),
        address: 250,
        speed: None,
        adb: Some(true),
        name: None,
        serial: Some(SERIAL.into()),
    };
    let on_the_bus = || Found {
        usb: vec![recovery.clone()],
        ..Found::default()
    };
    let blocker = |app: &App| app.snapshot().sideload_blocker();

    app.observe(&Found {
        asked_adb: true,
        adb_error: Some(AdbError::NoServer("refused".into())),
        ..on_the_bus()
    });
    assert_eq!(
        app.snapshot().device.unwrap().mode,
        ConnectionMode::AdbWaiting
    );
    assert_eq!(blocker(&app), Some(SideloadBlocker::NoAdb));
    // The server runs and has not seen the device yet.
    app.observe(&Found {
        asked_adb: true,
        ..on_the_bus()
    });
    assert_eq!(blocker(&app), Some(SideloadBlocker::AdbHidden));
    // A look at the USB bus alone says nothing about the server.
    app.observe(&on_the_bus());
    assert_eq!(blocker(&app), Some(SideloadBlocker::AdbHidden));

    let listed = Found {
        usb: vec![recovery.clone()],
        others: Vec::new(),
        ..scan_devices(&app.adb())
    };
    app.observe(&listed);
    let snapshot = app.snapshot();
    assert_eq!(snapshot.device.unwrap().mode, ConnectionMode::Recovery);
    assert_eq!(snapshot.port.as_deref(), Some("04E8:D001 [none:250]"));
    assert_eq!(blocker(&app), None);
    assert!(app.sideload(true).unwrap().success);
}

#[test]
fn the_wait_can_be_cancelled() {
    let (dir, mut app, _, events) = app(Phone {
        state: "unauthorized",
        ..Phone::default()
    });
    // Not authorized yet, so not possible yet.
    app.choose_sideload(&package(dir.path(), "r8q"));
    let blocker = app.snapshot().sideload_blocker();
    assert_eq!(blocker, Some(SideloadBlocker::Unauthorized));

    let (dir, mut app, phone, _) = self::app(Phone {
        state: "recovery",
        stock: true,
        by_hand: true,
        ..Phone::default()
    });
    drop(events);
    app.choose_sideload(&package(dir.path(), "r8q"));
    let cancel = app.cancel_flag();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1500));
        cancel.store(true, Ordering::Relaxed);
    });
    assert!(app.sideload(true).is_none());
    assert!(!app.state().is_busy());
    assert!(lock(&phone).received.is_empty());
}

#[test]
fn the_codename_names_the_device() {
    let (_dir, mut app, _, _) = app(Phone {
        state: "offline",
        ..Phone::default()
    });
    app.refresh();
    assert!(app.set_manual_model("a72q"));
    let device = app.snapshot().device.unwrap();
    assert_eq!(device.text(DeviceFact::MarketingName), Some("Galaxy A72"));
    assert_eq!(device.model(), None, "two models share this codename");
    assert!(app.set_manual_model("SM-G780G"));
    let device = app.snapshot().device.unwrap();
    assert_eq!(
        device.text(DeviceFact::MarketingName),
        Some("Galaxy S20 FE")
    );
    assert_eq!(device.text(DeviceFact::Codename), Some("r8q"));
    assert!(!app.set_manual_model("nothing"));
}
