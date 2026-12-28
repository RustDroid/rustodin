use std::path::{Path, PathBuf};

use rustodin_app::{App, FlashOptions, scan_devices};
use rustodin_core::{FirmwareKind, ModelNumber};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::Package;
use rustodin_simulator::SimulatedDevice;
use rustodin_validator::Verdict;
use serde_json::json;

use super::Exit;
use crate::args::Firmware;
use crate::output;

/// Prepares the device and loads the files. Returns why something was left out.
fn prepare(app: &mut App, firmware: &Firmware, extra: Option<PathBuf>) -> Option<ErrorCode> {
    match firmware.simulate {
        Some(scenario) => app.enter_simulator(scenario, SimulatedDevice::new(scenario)),
        None => {
            app.adjust(|settings| settings.ask_download_mode |= firmware.query);
            app.observe(&scan_devices(&app.adb()));
        }
    }
    if let Some(model) = &firmware.model {
        app.set_manual_model(model.as_str());
    }
    let mut paths = firmware.paths.clone();
    // Loaded last, so that it replaces the table inside the firmware.
    paths.extend(extra);
    app.load(&paths)
}

/// Says which files have the name of another device. They are not loaded until
/// [`App::answer_doubtful`].
fn doubts(app: &App) -> bool {
    let (lang, doubtful) = (app.settings().lang(), app.snapshot().doubtful);
    for file in doubtful.iter().flat_map(|d| &d.files) {
        let args = [
            ("file", file.name.as_str()),
            ("devices", file.made_for.as_str()),
        ];
        eprintln!("{}", lang.tf("cli.doubtful", &args));
    }
    doubtful.is_some()
}

/// Whether nothing would be left out. Writing only some of the files can leave a
/// device that does not start.
fn uses_every_file(app: &App, firmware: &Firmware) -> bool {
    let set = app.snapshot().firmware;
    let same_file = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    let lang = app.settings().lang();
    let mut unused = Vec::new();
    for (slot, package) in &set.duplicates {
        let used = set.slots.get(slot);
        if used.is_some_and(|used| same_file(&used.path, &package.path)) {
            continue;
        }
        // HOME_CSC replaces CSC on purpose.
        let replaced = package.kind.value == FirmwareKind::Csc
            && used.is_some_and(|used| used.kind.value == FirmwareKind::HomeCsc);
        if !replaced {
            unused.push(package);
        } else {
            let file = package.file_name();
            eprintln!("{}", lang.tf("cli.csc_replaced", &[("file", &file)]));
        }
    }
    // A folder may hold other images, but one that was named has to be used.
    let named = |package: &&Package| firmware.paths.contains(&package.path);
    unused.extend(set.extras.iter().filter(named));
    for package in &unused {
        let file = package.file_name();
        eprintln!("{}", lang.tf("cli.unused_file", &[("file", &file)]));
    }
    unused.is_empty()
}

const fn stopped_by(why: ErrorCode) -> Exit {
    match why {
        ErrorCode::FwOtherDevice => Exit::NotCompatible,
        _ => Exit::Failure,
    }
}

const fn exit_of(verdict: Verdict) -> Exit {
    if verdict.allows_flash() {
        Exit::Success
    } else {
        Exit::NotCompatible
    }
}

pub(super) fn analyze(app: &mut App, firmware: &Firmware, as_json: bool) -> Exit {
    if prepare(app, firmware, None) == Some(ErrorCode::FwOtherDevice) {
        return Exit::NotCompatible;
    }
    // Looking at a file is harmless, and the report repeats the warning.
    let trusted = doubts(app);
    app.answer_doubtful(trusted);
    let verdict = app.analyze_with_device();
    let lang = app.settings().lang();
    let snapshot = app.snapshot();
    let Some(report) = &snapshot.report else {
        return Exit::Failure;
    };
    if as_json {
        let files: Vec<_> = snapshot
            .firmware
            .packages()
            .map(|(slot, package)| {
                json!({
                    "slot": slot,
                    "kind": package.kind.value,
                    "path": package.path,
                    "bytes": package.len,
                    "version": package.version.as_ref().map(|v| &v.value.raw),
                    "facts": package.facts,
                })
            })
            .collect();
        let checks: Vec<_> = report
            .checks
            .iter()
            .map(|check| {
                json!({
                    "id": check.id.name(),
                    "outcome": check.outcome,
                    "critical": check.critical,
                    "text": check.explanation(lang),
                    "code": check.code,
                })
            })
            .collect();
        println!(
            "{:#}",
            json!({ "verdict": report.verdict, "files": files, "checks": checks })
        );
    } else {
        output::firmware(app, lang);
        output::compatibility(report, lang);
    }
    verdict.map_or(Exit::Failure, exit_of)
}

pub(super) fn dry_run(app: &mut App, firmware: &Firmware, pit: Option<PathBuf>) -> Exit {
    if let Some(why) = prepare(app, firmware, pit) {
        return stopped_by(why);
    }
    let trusted = doubts(app);
    app.answer_doubtful(trusted);
    if !uses_every_file(app, firmware) {
        return Exit::Failure;
    }
    let lang = app.settings().lang();
    let Some(report) = app.dry_run() else {
        return Exit::Failure;
    };
    output::firmware(app, lang);
    output::operation(&report, lang);
    match app.snapshot().report.as_ref().map(|r| r.verdict) {
        Some(Verdict::Incompatible) => Exit::NotCompatible,
        _ if report.success => Exit::Success,
        _ => Exit::Failure,
    }
}

/// `hardware` is the model typed as confirmation. Without it only the simulator
/// can be written to.
pub(super) fn flash(
    app: &mut App,
    firmware: &Firmware,
    hardware: Option<ModelNumber>,
    auto_reboot: bool,
) -> Exit {
    let lang = app.settings().lang();
    app.adjust(|settings| settings.hardware_flash = hardware.is_some());
    // Never only a part of what was asked for.
    if let Some(why) = prepare(app, firmware, None) {
        return stopped_by(why);
    }
    if doubts(app) {
        eprintln!("{}", lang.t("cli.doubtful_flash"));
        return Exit::NotCompatible;
    }
    if !uses_every_file(app, firmware) {
        return Exit::Failure;
    }
    let confirmed = match (
        &hardware,
        app.snapshot().device.as_ref().and_then(|d| d.model()),
    ) {
        (Some(typed), Some(model)) if *typed == model => true,
        (Some(typed), model) => {
            let known = model.map_or_else(|| "?".to_owned(), |m| m.to_string());
            eprintln!(
                "{}",
                lang.tf(
                    "cli.confirm_mismatch",
                    &[("typed", typed.as_str()), ("model", &known)]
                )
            );
            return Exit::Failure;
        }
        (None, _) => false,
    };
    let Some(report) = app.flash(FlashOptions {
        auto_reboot,
        confirmed,
        // Only the window can explain what this means before asking.
        accept_unrecognized: false,
    }) else {
        let verdict = app.snapshot().report.as_ref().map(|r| r.verdict);
        return if verdict == Some(Verdict::Incompatible) {
            Exit::NotCompatible
        } else {
            Exit::Failure
        };
    };
    output::operation(&report, lang);
    if report.success {
        Exit::Success
    } else {
        Exit::Failure
    }
}
