//! Files made for another phone, loaded with a Galaxy S20 FE connected.

#![allow(clippy::unwrap_used)]

mod phone;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use phone::{Phone, connect};
use rustodin_app::{App, Event, FlashOptions, Found, scan_devices};
use rustodin_core::{AppState, FirmwareFact, Slot};
use rustodin_diagnostics::{Diagnosis, ErrorCode};
use rustodin_firmware::Fit;
use rustodin_firmware::avb::build_for_tests as vbmeta;
use rustodin_firmware::ramdisk::build_for_tests as recovery;
use rustodin_logging::LogHub;
use rustodin_simulator::{Scenario, SimulatedDevice};
use rustodin_storage::{Paths, Storage};
use rustodin_validator::{CheckId, Outcome, Verdict};
use tempfile::TempDir;

type Problems = Arc<Mutex<Vec<Diagnosis>>>;

/// The device behind the stand-in is an `r8q`.
fn app() -> (TempDir, App, Problems) {
    let dir = tempfile::tempdir().unwrap();
    let (client, _) = connect(Phone {
        state: "device",
        ..Phone::default()
    });
    let problems = Problems::default();
    let sink = Arc::clone(&problems);
    let app = App::new(
        Storage::new(Paths::at(dir.path().join("data"))),
        LogHub::default(),
        Box::new(move |event| {
            if let Event::Problem(diagnosis) = event {
                sink.lock().unwrap().push(diagnosis);
            }
        }),
    )
    .with_adb(client);
    (dir, app, problems)
}

fn plug(app: &mut App) {
    let mut found = scan_devices(&app.adb());
    found.usb.clear();
    found.others.clear();
    app.observe(&found);
}

fn save(dir: &TempDir, name: &str, data: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, data).unwrap();
    path
}

fn fox(dir: &TempDir, codename: &str) -> PathBuf {
    let image = recovery(&format!("ro.product.device={codename}\n"), true);
    save(dir, "OrangeFox.img", &image)
}

fn package(dir: &TempDir, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in files {
        let mut header = tar::Header::new_ustar();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, *data).unwrap();
    }
    save(dir, name, &builder.into_inner().unwrap())
}

fn codes(problems: &Problems) -> Vec<ErrorCode> {
    problems.lock().unwrap().iter().map(|p| p.code).collect()
}

#[test]
fn a_file_that_names_another_phone_is_not_loaded() {
    let (dir, mut app, problems) = app();
    plug(&mut app);
    let print = "samsung/r9qxxx/r9q:13/TP1A.220624.014/G990BXXU5EWK1:user/release-keys";
    let table = vbmeta(&[("com.android.build.system.fingerprint", print)]);
    let recovery = fox(&dir, "r9q");
    let vbmeta = save(&dir, "vbmeta.img", &table);
    let stock = package(
        &dir,
        "AP_mine.tar",
        &[("vbmeta.img", &table), ("super.img", b"x")],
    );
    for path in [&recovery, &vbmeta, &stock] {
        problems.lock().unwrap().clear();
        let refused = app.load(std::slice::from_ref(path));
        assert_eq!(refused, Some(ErrorCode::FwOtherDevice));
        assert!(app.snapshot().firmware.is_empty(), "{path:?}");
        assert_eq!(codes(&problems), [ErrorCode::FwOtherDevice], "{path:?}");
        assert_eq!(app.state(), AppState::Connected);
        app.assign(Slot::Ap, path);
        assert!(app.snapshot().firmware.is_empty(), "{path:?} in a slot");
    }
    let text = |key: &str| {
        let problems = problems.lock().unwrap();
        let context = problems[0].context.clone();
        context.into_iter().find(|(k, _)| k == key).unwrap().1
    };
    assert_eq!(text("context.file"), "AP_mine.tar");
    assert_eq!(text("context.made_for"), "Galaxy S21 FE 5G (r9q)");
    assert_eq!(text("context.device"), "Galaxy S20 FE (r8q)");
    assert!(app.library().entries.is_empty());
}

#[test]
fn a_file_for_this_phone_is_loaded_and_recognized() {
    let (dir, mut app, problems) = app();
    plug(&mut app);
    app.load(&[fox(&dir, "r8q")]);
    assert!(codes(&problems).is_empty());
    let snapshot = app.snapshot();
    let slot = snapshot.slot(Slot::Ap).unwrap();
    assert_eq!(slot.fit, Some(Fit::Matches));
    assert_eq!(slot.made_for, "Galaxy S20 FE (r8q)");
    let codename = snapshot.firmware_fact(FirmwareFact::Codename).unwrap();
    assert_eq!(codename.value, "r8q");
    let report = snapshot.report.unwrap();
    assert_eq!(report.get(CheckId::Model).unwrap().outcome, Outcome::Pass);
}

#[test]
fn a_name_about_another_phone_waits_for_an_answer() {
    let (dir, mut app, problems) = app();
    plug(&mut app);
    let path = save(&dir, "vbmeta-r9q.img", &vbmeta(&[]));
    let waiting = |app: &App| app.snapshot().doubtful.is_some();

    app.load(std::slice::from_ref(&path));
    assert!(app.snapshot().firmware.is_empty());
    let doubtful = app.snapshot().doubtful.unwrap();
    assert_eq!(doubtful.files[0].name, "vbmeta-r9q.img");
    assert_eq!(doubtful.files[0].made_for, "Galaxy S21 FE 5G (r9q)");
    app.answer_doubtful(false);
    assert!(!waiting(&app) && app.snapshot().firmware.is_empty());

    for choose in [App::load_path as fn(&mut App, &Path), App::load_in_ap] {
        choose(&mut app, &path);
        assert!(waiting(&app) && app.snapshot().firmware.is_empty());
        app.answer_doubtful(true);
        assert!(!waiting(&app));
        let snapshot = app.snapshot();
        assert_eq!(snapshot.slot(Slot::Ap).unwrap().fit, Some(Fit::Doubtful));
        let report = snapshot.report.unwrap();
        let check = report.get(CheckId::Model).unwrap();
        assert_eq!(check.key, "check.model.image_doubtful");
        app.reset();
    }
    assert!(codes(&problems).is_empty(), "a question is not a problem");
}

/// The two ways to load a file, with one signature.
trait Choose {
    fn load_path(&mut self, path: &Path);
    fn load_in_ap(&mut self, path: &Path);
}

impl Choose for App {
    fn load_path(&mut self, path: &Path) {
        self.load(&[path.to_owned()]);
    }

    fn load_in_ap(&mut self, path: &Path) {
        self.assign(Slot::Ap, path);
    }
}

#[test]
fn the_parts_of_one_firmware_are_refused_together() {
    let (dir, mut app, problems) = app();
    plug(&mut app);
    let print = "samsung/r9qxxx/r9q:13/TP1A.220624.014/G990BXXU5EWK1:user/release-keys";
    let table = vbmeta(&[("com.android.build.system.fingerprint", print)]);
    let ap = "AP_G990BXXU5EWK1_MULTI_CERT.tar";
    let csc = "HOME_CSC_OXM_G990BOXM5EWK1_MULTI_CERT.tar";
    let paths = [
        package(&dir, csc, &[("cache.img", b"x")]),
        package(&dir, ap, &[("super.img", b"x"), ("vbmeta.img", &table)]),
    ];
    app.load(&paths);
    let snapshot = app.snapshot();
    assert!(snapshot.firmware.is_empty() && snapshot.doubtful.is_none());
    assert_eq!(codes(&problems), [ErrorCode::FwOtherDevice], "said once");
    let files = problems.lock().unwrap()[0].context[0].1.clone();
    assert!(files.contains(ap) && files.contains(csc), "{files}");
}

#[test]
fn a_phone_connected_later_is_compared_too() {
    let (dir, mut app, _) = app();
    app.load(&[fox(&dir, "r9q")]);
    assert!(
        !app.snapshot().firmware.is_empty(),
        "nothing to compare with"
    );
    plug(&mut app);
    assert_eq!(app.analyze(), Some(Verdict::Incompatible));
    let report = app.snapshot().report.unwrap();
    let check = report.get(CheckId::Model).unwrap();
    assert_eq!(check.code, Some(ErrorCode::FwOtherDevice));
    assert!(!report.unrecognized, "no button lifts this block");
    let accept = FlashOptions {
        auto_reboot: true,
        confirmed: true,
        accept_unrecognized: true,
    };
    assert!(app.flash(accept).is_none());
    app.observe(&Found::default());
    let report = app.snapshot().report.unwrap();
    assert_ne!(report.get(CheckId::Model).unwrap().outcome, Outcome::Fail);
}

#[test]
fn any_firmware_can_be_tried_on_the_simulator() {
    let (dir, mut app, problems) = app();
    app.enter_simulator(Scenario::Success, SimulatedDevice::new(Scenario::Success));
    app.load(&[fox(&dir, "r9q")]);
    assert!(!app.snapshot().firmware.is_empty());
    assert!(codes(&problems).is_empty());
    assert_eq!(app.analyze(), Some(Verdict::Incompatible));
}
