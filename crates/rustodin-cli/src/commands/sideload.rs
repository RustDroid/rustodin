use std::path::Path;

use rustodin_app::{App, scan_devices};
use rustodin_core::DeviceFact;
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::{Fit, OtaPackage};

use super::Exit;
use crate::output;

pub(super) fn run(app: &mut App, file: &Path, confirm: bool, logs: bool) -> Exit {
    let lang = app.settings().lang();
    app.adjust(|settings| settings.install_logs = logs);
    app.observe(&scan_devices(&app.adb()));
    if app.choose_sideload(file) == Some(ErrorCode::FwOtherDevice) {
        return Exit::NotCompatible;
    }
    let snapshot = app.snapshot();
    let Some(package) = &snapshot.sideload else {
        return Exit::Failure;
    };
    describe(package, lang);
    if let Some(device) = &snapshot.device {
        let facts = [
            DeviceFact::MarketingName,
            DeviceFact::Model,
            DeviceFact::Codename,
        ];
        let rows: Vec<(&str, String)> = facts
            .iter()
            .filter_map(|fact| Some((lang.t(fact.key()), device.text(*fact)?.to_owned())))
            .collect();
        println!("\n{}", lang.t(device.mode.key()));
        output::pairs(&rows);
    }
    let fit = snapshot.sideload_fit().unwrap_or(Fit::Unknown);
    let devices = package.origin.made_for(snapshot.target().as_ref());
    println!("\n{}\n", lang.tf(fit.key(), &[("devices", &devices)]));
    if fit == Fit::OtherDevice {
        return Exit::NotCompatible;
    }
    if !confirm {
        println!("{}", lang.t("cli.sideload_confirm"));
        return Exit::Success;
    }
    let Some(report) = app.sideload(true) else {
        return Exit::Failure;
    };
    output::operation(&report, lang);
    if let Some(folder) = &report.logs {
        println!("{}", folder.display());
    }
    if report.success {
        Exit::Success
    } else {
        Exit::Failure
    }
}

fn describe(package: &OtaPackage, lang: rustodin_core::Lang) {
    let mut rows = vec![(
        lang.t("cli.package"),
        format!("{} ({})", package.file_name(), lang.bytes(package.len)),
    )];
    let devices = package.origin.made_for(None);
    if !devices.is_empty() {
        rows.push((lang.t("cli.devices"), devices));
    }
    if let Some(build) = &package.build {
        rows.push((lang.t("cli.build"), build.clone()));
    }
    output::pairs(&rows);
    if package.wipes {
        println!("{}", lang.t("cli.wipes"));
    }
    if !package.signed {
        println!("{}", lang.t("cli.unsigned"));
    }
}
