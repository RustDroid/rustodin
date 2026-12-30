//! Everything known about the device, and the tools that act on it.

use std::sync::Arc;

use eframe::egui::{Grid, ProgressBar, ScrollArea, Ui};
use rustodin_adb::RebootTarget;
use rustodin_app::{Found, Snapshot};
use rustodin_core::catalog::{self, KnownModel};
use rustodin_core::privacy::mask;
use rustodin_core::{ConnectionMode, DeviceFact};
use rustodin_diagnostics::Coded;
use rustodin_usb::UsbMode;
use rustodin_validator::DeviceIdentity;

use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::{Tone, bold, colors};
use crate::widgets::{
    Look, action, button, button_if, card, cookie, field, group, icon, notice, origin, toned,
};
use crate::worker::Command;

#[derive(Debug, Default)]
pub(crate) struct DevicePanel {
    pub(crate) connection: Option<Found>,
    pub(crate) model_refused: bool,
    typed_model: String,
    /// Known models that match what was typed.
    suggestions: Vec<&'static KnownModel>,
    reveal: bool,
}

impl Rustodin {
    pub(crate) fn device_page(&mut self, ui: &mut Ui) {
        let snapshot = Arc::clone(&self.snapshot);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.hero(ui, &snapshot);
            ui.add_space(6.0);
            self.adb_notice(ui, &snapshot);
            if snapshot.device.is_some() {
                self.device_table(ui, &snapshot);
            } else {
                let fill = colors(ui).card();
                card(ui, fill, |ui| self.manual_model(ui, &snapshot));
            }
            ui.add_space(6.0);
            self.device_tools(ui, &snapshot);
            ui.add_space(6.0);
            self.connection_check(ui, &snapshot);
        });
    }

    fn device_table(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, lang.t("gui.device.title"), |ui| {
            let Some(device) = snapshot.device.as_deref() else {
                return;
            };
            match snapshot.identity {
                DeviceIdentity::Reported => {}
                DeviceIdentity::CarriedOver => {
                    toned(
                        ui,
                        Tone::Amber,
                        icon::INFO,
                        lang.t("gui.device.carried_over"),
                    );
                }
                DeviceIdentity::Manual => {
                    toned(ui, Tone::Amber, icon::INFO, lang.t("gui.device.manual"));
                }
            }
            let hide = self.settings.hide_identifiers && !self.device.reveal;
            Grid::new("device")
                .num_columns(2)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for fact in DeviceFact::ALL {
                        ui.weak(lang.t(fact.key()));
                        let Some(value) = device.facts.get(fact) else {
                            ui.weak(lang.t("gui.unavailable"));
                            ui.end_row();
                            continue;
                        };
                        ui.horizontal(|ui| {
                            if fact.is_personal() {
                                let text = if hide {
                                    mask(&value.value)
                                } else {
                                    value.value.clone()
                                };
                                ui.label(text);
                                let label = if hide {
                                    "gui.device.reveal"
                                } else {
                                    "gui.device.hide"
                                };
                                if self.settings.hide_identifiers
                                    && ui.small_button(lang.t(label)).clicked()
                                {
                                    self.device.reveal = hide;
                                }
                            } else {
                                let text = match (*fact, value.value.as_str()) {
                                    (DeviceFact::BootloaderLock, "locked") => {
                                        lang.t("gui.device.locked")
                                    }
                                    (DeviceFact::BootloaderLock, "unlocked") => {
                                        lang.t("gui.device.unlocked")
                                    }
                                    (_, text) => text,
                                };
                                ui.label(text);
                            }
                            origin(ui, lang, value);
                        });
                        ui.end_row();
                    }
                });
            if let Some(model) = device.model()
                && snapshot.simulator.is_none()
                && catalog::find(model.as_str()).is_none()
            {
                toned(ui, Tone::Grey, icon::INFO, lang.t("gui.device.not_listed"));
            }
            if device.model().is_none() || snapshot.identity == DeviceIdentity::Manual {
                self.manual_model(ui, snapshot);
            }
        });
    }

    /// Says that there is no Samsung device, and what is there instead.
    pub(crate) fn no_device(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        if let Some(brand) = &snapshot.other_brand {
            notice(ui, Tone::Amber, icon::WARNING, |ui| {
                ui.label(bold(lang.tf("gui.device.other_brand", &[("brand", brand)])));
                ui.label(lang.t("gui.device.only_samsung"));
            });
            ui.add_space(4.0);
        } else {
            let scheme = colors(ui);
            ui.horizontal(|ui| {
                let (back, front) = (scheme.container_highest, scheme.on_surface_variant);
                cookie(ui, 58.0, icon::PLUG, back, front);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(bold(lang.t("gui.device.none")).size(17.0));
                    ui.weak(lang.t("gui.device.connect"));
                });
            });
            ui.add_space(4.0);
        }
        if button(ui, Look::Tonal, icon::HELP, lang.t("gui.device.help")).clicked() {
            self.open_guide("device-not-detected");
        }
    }

    /// The model can be typed when the device does not report it. The analysis
    /// then never gives its best verdict.
    fn manual_model(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        if snapshot.simulator.is_some() {
            return;
        }
        ui.label(lang.t("gui.device.type_model"));
        ui.horizontal(|ui| {
            let field = field(&mut self.device.typed_model)
                .hint_text("SM-S918B, r8q, S20 FE")
                .desired_width(190.0);
            let response = ui.add(field).accessible_name(lang.t("device.model"));
            if response.changed() {
                self.device.model_refused = false;
                let text = self.device.typed_model.trim();
                self.device.suggestions = if text.len() < 3 {
                    Vec::new()
                } else {
                    catalog::search(text).take(SUGGESTIONS).collect()
                };
            }
            let entered =
                response.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
            if button(ui, Look::Tonal, "", lang.t("gui.device.use_model")).clicked() || entered {
                self.device.model_refused = false;
                self.device.suggestions.clear();
                self.send(Command::SetModel(self.device.typed_model.clone()));
            }
        });
        let mut chosen = None;
        for model in &self.device.suggestions {
            let text = format!("{}  ·  {}", model.number, model.name);
            if button(ui, Look::Text, icon::PHONE, &text).clicked() {
                chosen = Some(model.number);
            }
        }
        if let Some(number) = chosen {
            number.clone_into(&mut self.device.typed_model);
            self.device.suggestions.clear();
            self.send(Command::SetModel(number.to_owned()));
        }
        if self.device.model_refused {
            toned(
                ui,
                Tone::Red,
                icon::FAIL,
                lang.t("gui.device.model_refused"),
            );
        }
    }

    /// Why the device cannot be restarted from here.
    pub(crate) fn restart_blocker(&self, snapshot: &Snapshot) -> Result<(), &'static str> {
        let mode = snapshot.device.as_ref().map(|d| d.mode).unwrap_or_default();
        self.tool_blocker(
            snapshot,
            mode.accepts_adb_commands(),
            match mode {
                ConnectionMode::Disconnected => "gui.why.no_device",
                ConnectionMode::Download => "gui.why.download_no_adb",
                ConnectionMode::AdbUnauthorized => "gui.why.unauthorized",
                ConnectionMode::AdbWaiting if snapshot.adb_answers => "sideload.why.adb_hidden",
                ConnectionMode::AdbWaiting => "sideload.why.no_adb",
                _ => "gui.why.no_adb",
            },
        )
    }

    /// Every disabled tool says why.
    fn tool_blocker(
        &self,
        snapshot: &Snapshot,
        ready: bool,
        key: &'static str,
    ) -> Result<(), &'static str> {
        let reason = if snapshot.state.is_busy() {
            "gui.why.busy"
        } else if snapshot.simulator.is_some() {
            "gui.why.simulator"
        } else if ready {
            return Ok(());
        } else {
            key
        };
        Err(self.lang.t(reason))
    }

    /// One button for every way to restart the device.
    pub(crate) fn restart_button(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let allowed = self.restart_blocker(snapshot);
        ui.add_enabled_ui(allowed.is_ok(), |ui| {
            let text = lang.t("gui.tools.restart");
            let menu = ui.menu_button((icon::RESTART, bold(text)), |ui| {
                for (target, key, hint) in [
                    (
                        RebootTarget::Recovery,
                        "gui.tools.recovery",
                        "gui.tools.recovery_hint",
                    ),
                    (
                        RebootTarget::Download,
                        "gui.tools.download",
                        "gui.tools.download_hint",
                    ),
                    (
                        RebootTarget::System,
                        "gui.tools.system",
                        "gui.tools.system_hint",
                    ),
                ] {
                    if ui.button(lang.t(key)).on_hover_text(lang.t(hint)).clicked() {
                        self.send(Command::Reboot(target));
                        ui.close();
                    }
                }
            });
            menu.response
                .accessible_name(text)
                .on_hover_text(lang.t("gui.tools.restart_hint"))
                .on_disabled_hover_text(allowed.err().unwrap_or_default());
        });
    }

    /// How far the download of `adb` is. Returns false without one.
    pub(crate) fn adb_progress(&mut self, ui: &mut Ui) -> bool {
        let Some(task) = &self.adb_download else {
            return false;
        };
        let done = task.fraction(ui.ctx());
        ui.add(
            ProgressBar::new(done)
                .desired_width(150.0)
                .show_percentage(),
        );
        if button(ui, Look::Tonal, "", self.lang.t("gui.cancel")).clicked() {
            // The task stops when it is dropped.
            self.adb_download = None;
        }
        true
    }

    /// Offers the download of `adb`, or shows how far it is.
    fn adb_button(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if self.adb_progress(ui) {
            return;
        }
        let installed;
        let allowed = if let Some(program) = &self.adb_program {
            installed = lang.tf(
                "gui.adb.installed",
                &[("path", &program.display().to_string())],
            );
            Err(installed.as_str())
        } else if rustodin_adb::release().is_none() {
            Err(lang.t("gui.adb.unavailable"))
        } else {
            Ok(())
        };
        let (text, hint) = (lang.t("gui.adb.download"), lang.t("gui.adb.download_hint"));
        if action(ui, allowed, icon::DOWNLOAD, text, hint) {
            self.offer_adb();
        }
    }

    fn device_tools(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let mode = snapshot.device.as_ref().map(|d| d.mode).unwrap_or_default();
        let always = self.tool_blocker(snapshot, true, "");
        group(ui, lang.t("gui.tools.title"), |ui| {
            ui.horizontal_wrapped(|ui| {
                self.restart_button(ui, snapshot);
                if let Err(reason) = self.restart_blocker(snapshot) {
                    ui.weak(reason);
                }
            });
            ui.add_space(4.0);
            ui.label(bold(lang.t("gui.tools.connection")));
            ui.horizontal_wrapped(|ui| {
                let (text, hint) = (
                    lang.t("gui.tools.refresh"),
                    lang.t("gui.tools.refresh_hint"),
                );
                if action(ui, always, icon::REFRESH, text, hint) {
                    self.send(Command::Refresh);
                }
                let text = lang.t("gui.tools.start_adb");
                let hint = lang.t("gui.tools.start_adb_hint");
                if action(ui, always, icon::PLUG, text, hint) {
                    self.send(Command::StartAdb);
                }
                self.adb_button(ui);
                let ready = self
                    .tool_blocker(
                        snapshot,
                        mode == ConnectionMode::Download,
                        "gui.why.download_mode",
                    )
                    .and(if snapshot.session_open {
                        Err(lang.t("gui.why.session_open"))
                    } else {
                        Ok(())
                    });
                let (text, hint) = (lang.t("gui.tools.query"), lang.t("gui.tools.query_hint"));
                if action(ui, ready, icon::PHONE, text, hint) {
                    self.send(Command::QueryDevice);
                }
            });
        });
    }

    fn connection_check(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, lang.t("gui.check.title"), |ui| {
            ui.horizontal_wrapped(|ui| {
                let busy = snapshot.state.is_busy();
                let text = lang.t("gui.check.run");
                if button_if(ui, !busy, Look::Tonal, icon::TOOLS, text).clicked() {
                    self.send(Command::CheckConnection);
                }
                if button(ui, Look::Tonal, icon::SAVE, lang.t("gui.check.report")).clicked() {
                    self.files.ask(Purpose::SupportReport);
                }
            });
            if snapshot.unstable_usb {
                toned(ui, Tone::Amber, icon::WARNING, lang.t("gui.check.unstable"));
            }
            let mut guide = None;
            if let Some(found) = &self.device.connection {
                guide = connection_lines(ui, lang, found);
            }
            if let Some(slug) = guide {
                self.open_guide(slug);
            }
        });
    }
}

/// Models listed under the field.
const SUGGESTIONS: usize = 6;

/// Explains what the computer sees. Returns the guide the user asked for.
fn connection_lines(ui: &mut Ui, lang: rustodin_core::Lang, found: &Found) -> Option<&'static str> {
    let mut guide = None;
    let mut line = |ui: &mut Ui, tone, mark, text: &str, slug: Option<&'static str>| {
        ui.horizontal_wrapped(|ui| {
            toned(ui, tone, mark, text);
            if let Some(slug) = slug
                && ui.small_button(lang.t("gui.open_guide")).clicked()
            {
                guide = Some(slug);
            }
        });
    };
    match &found.usb_error {
        Some(error) => {
            line(
                ui,
                Tone::Red,
                icon::FAIL,
                &format!("USB: {error}"),
                Some(error.code().guide()),
            );
        }
        None if found.usb.is_empty() => {
            line(
                ui,
                Tone::Grey,
                icon::PLUG,
                lang.t("gui.check.no_usb"),
                Some("device-not-detected"),
            );
        }
        None => {
            for device in &found.usb {
                let mode = match device.mode {
                    UsbMode::Download => "mode.download",
                    _ => "gui.check.running",
                };
                let speed = device
                    .speed
                    .map(|s| format!(" · {}", s.label()))
                    .unwrap_or_default();
                let text = format!(
                    "USB {:04X}:{:04X} · {}{speed} · {}",
                    device.vendor,
                    device.product,
                    device.location(),
                    lang.t(mode)
                );
                line(ui, Tone::Green, icon::OK, &text, None);
            }
        }
    }
    for phone in &found.others {
        let text = format!(
            "USB {:04X}:{:04X} · {}",
            phone.vendor,
            phone.product,
            lang.tf("gui.device.other_brand", &[("brand", &phone.brand)])
        );
        line(ui, Tone::Amber, icon::WARNING, &text, None);
    }
    match &found.adb_error {
        Some(error) => {
            let text = format!("ADB: {}", error.code().text(lang).name);
            line(
                ui,
                Tone::Amber,
                icon::WARNING,
                &text,
                Some(error.code().guide()),
            );
        }
        None => {
            let text = lang.tf("gui.check.adb", &[("count", &found.adb.len().to_string())]);
            line(ui, Tone::Green, icon::OK, &text, None);
        }
    }
    let hint = if cfg!(windows) {
        "gui.check.windows"
    } else if cfg!(target_os = "macos") {
        "gui.check.macos"
    } else {
        "gui.check.linux"
    };
    line(ui, Tone::Grey, icon::INFO, lang.t(hint), Some("driver"));
    guide
}
