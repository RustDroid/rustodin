use std::path::{Path, PathBuf};

use rustodin_app::{App, FlashOptions, scan_devices};
use rustodin_core::{ConnectionMode, FirmwareKind, Lang, ModelNumber};
use rustodin_diagnostics::ErrorCode;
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
        app.set_manual_model(model);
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
        err!("{}", lang.tf("cli.doubtful", &args));
    }
    doubtful.is_some()
}

/// Names of images in one message.
const SHOWN: usize = 5;

/// Whether nothing would be left out. Writing only some of the files can leave a
/// device that does not start.
fn uses_every_file(app: &App, firmware: &Firmware) -> bool {
    let set = app.snapshot().firmware;
    let same_file = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    let duplicates = set.duplicates.iter().filter(|(slot, package)| {
        !set.slots.get(slot).is_some_and(|used| {
            // HOME_CSC replaces CSC on purpose.
            (used.kind.value == FirmwareKind::HomeCsc && package.kind.value == FirmwareKind::Csc)
                || same_file(&used.path, &package.path)
        })
    });
    // A folder may hold other images, but one that was named has to be used.
    let extras = set
        .extras
        .iter()
        .filter(|package| firmware.paths.contains(&package.path));
    let lang = app.settings().lang();
    let mut complete = true;
    for (_, package) in duplicates {
        complete = false;
        let args = [("file", package.file_name())];
        err!("{}", tell(lang, "cli.unused_file", &args));
    }
    for package in extras {
        complete = false;
        let names = package.images.iter().map(|image| image.name.as_str());
        let names: Vec<&str> = names.take(SHOWN).collect();
        let more = if package.images.len() > SHOWN {
            "…"
        } else {
            ""
        };
        let args = [
            ("file", package.file_name()),
            ("images", names.join(", ") + more),
        ];
        err!("{}", tell(lang, "cli.unknown_file", &args));
    }
    complete
}

fn tell(lang: Lang, key: &str, args: &[(&str, String)]) -> String {
    let args: Vec<_> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    lang.tf(key, &args)
}

/// Why there is no model to compare with the one that was typed.
fn explain_unknown_model(app: &App) {
    let lang = app.settings().lang();
    let snapshot = app.snapshot();
    let last = snapshot.last_problem.as_ref().map(|problem| problem.code);
    let key = match snapshot.device.as_ref().map(|device| device.mode) {
        // That was already explained.
        None if last == Some(ErrorCode::UsbMultiple) => return,
        None => "cli.flash_no_device",
        Some(ConnectionMode::Download) if app.session_used() => "cli.flash_used",
        Some(ConnectionMode::Download) => "cli.flash_silent",
        Some(_) => "cli.flash_other_mode",
    };
    err!("{}", lang.t(key));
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
        out!(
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
        err!("{}", lang.t("cli.doubtful_flash"));
        return Exit::NotCompatible;
    }
    if !uses_every_file(app, firmware) {
        return Exit::Failure;
    }
    let model = app.snapshot().device.as_ref().and_then(|d| d.model());
    let confirmed = match (&hardware, model) {
        (Some(typed), Some(model)) if *typed == model => true,
        (Some(typed), Some(model)) => {
            let args = [("typed", typed.to_string()), ("model", model.to_string())];
            err!("{}", tell(lang, "cli.confirm_mismatch", &args));
            return Exit::Failure;
        }
        (Some(_), None) => {
            explain_unknown_model(app);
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
