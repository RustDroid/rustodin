use rustodin_adb::RebootTarget;
use rustodin_app::{App, scan_devices};
use rustodin_core::privacy::mask;
use rustodin_core::{DeviceFact, Lang};
use rustodin_diagnostics::Coded;
use serde_json::json;

use super::Exit;
use crate::output;

pub(super) fn list(app: &mut App, json: bool, query: bool, show_serial: bool) -> Exit {
    let found = scan_devices(&app.adb());
    app.adjust(|settings| settings.ask_download_mode |= query);
    app.observe(&found);
    let lang = app.settings().lang();
    let snapshot = app.snapshot();
    if json {
        let facts = snapshot.device.as_ref().map(|device| {
            let facts: serde_json::Map<String, serde_json::Value> = device
                .facts
                .iter()
                .filter(|(fact, _)| show_serial || !fact.is_personal())
                .filter_map(|(fact, value)| {
                    let key = fact.key().rsplit('.').next()?.to_owned();
                    Some((key, json!({ "value": value.value, "source": value.source, "confidence": value.confidence })))
                })
                .collect();
            json!({ "mode": device.mode, "facts": facts })
        });
        out!(
            "{:#}",
            json!({ "usb": found.usb, "adb": found.adb.len(), "device": facts })
        );
        return Exit::Success;
    }
    if found.usb.is_empty() && snapshot.device.is_none() {
        out!("{}", lang.t("cli.no_device"));
    }
    for device in &found.usb {
        out!(
            "{}  {:04x}:{:04x}",
            device.location(),
            device.vendor,
            device.product
        );
    }
    if let Some(error) = &found.usb_error {
        err!("USB: {}", explain(error, lang));
    }
    if let Some(error) = &found.adb_error {
        err!("ADB: {}", explain(error, lang));
    }
    if let Some(device) = &snapshot.device {
        out!("\n{}", lang.t(device.mode.key()));
        let rows: Vec<(&str, String)> = DeviceFact::ALL
            .iter()
            .filter_map(|fact| {
                let value = &device.facts.get(fact)?.value;
                let hidden = fact.is_personal() && !show_serial;
                Some((
                    lang.t(fact.key()),
                    if hidden { mask(value) } else { value.clone() },
                ))
            })
            .collect();
        output::pairs(&rows);
    }
    Exit::Success
}

fn explain(error: &(impl Coded + std::error::Error), lang: Lang) -> String {
    let code = error.code();
    format!("{} [{code}] {error}", code.text(lang).name)
}

pub(super) fn reboot(app: &mut App, target: RebootTarget) -> Exit {
    app.observe(&scan_devices(&app.adb()));
    app.reboot(target);
    Exit::Success
}
