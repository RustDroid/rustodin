//! ADB Sideload: one file, one confirmation, and the rest by itself.

use std::sync::Arc;

use eframe::egui::{Grid, ScrollArea, Ui, vec2};
use rustodin_app::{SideloadBlocker, Snapshot};
use rustodin_core::{AppState, ConnectionMode, Lang};
use rustodin_firmware::{Fit, OtaPackage, Target};

use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::{Tone, bold, colors};
use crate::widgets::{
    Look, button, button_if, card, cookie, group, icon, icon_button, notice, row, sized_button,
    switch, toned, truncated,
};
use crate::worker::Command;

pub(crate) const fn fit_look(fit: Fit) -> (Tone, &'static str) {
    match fit {
        Fit::Matches => (Tone::Green, icon::OK),
        Fit::Named => (Tone::Blue, icon::INFO),
        Fit::Unknown => (Tone::Grey, icon::UNKNOWN),
        Fit::OtherVariant => (Tone::Amber, icon::WARNING),
        Fit::Doubtful => (Tone::Amber, icon::WARNING),
        Fit::OtherDevice => (Tone::Red, icon::FAIL),
    }
}

impl Rustodin {
    pub(crate) fn sideload_page(&mut self, ui: &mut Ui) {
        let snapshot = Arc::clone(&self.snapshot);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.hero(ui, &snapshot);
            ui.add_space(8.0);
            self.sideload_access(ui, &snapshot);
            if snapshot.state.is_busy() {
                self.operation_panel(ui, &snapshot);
                ui.add_space(8.0);
            }
            self.package_card(ui, &snapshot);
            ui.add_space(8.0);
            self.install_logs(ui, &snapshot);
            ui.add_space(8.0);
            self.sideload_steps(ui);
        });
    }

    /// Why nothing can be sent now, or what the device is waiting for.
    fn sideload_access(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        if snapshot.state == AppState::Waiting {
            notice(ui, Tone::Amber, icon::CLOCK, |ui| {
                ui.label(bold(lang.t("gui.sideload.waiting")));
                ui.label(lang.t("gui.sideload.waiting_hint"));
            });
            ui.add_space(8.0);
            return;
        }
        let (tone, mark) = match snapshot.sideload_access() {
            // The page of the device already says that there is none.
            None | Some(SideloadBlocker::Busy | SideloadBlocker::NoDevice) => return,
            Some(SideloadBlocker::DownloadMode) => (Tone::Amber, icon::LOCK),
            Some(_) => (Tone::Amber, icon::WARNING),
        };
        let Some(blocker) = snapshot.sideload_access() else {
            return;
        };
        if self.adb_notice(ui, snapshot) {
            return;
        }
        notice(ui, tone, mark, |ui| {
            ui.label(bold(lang.t("gui.sideload.off")));
            ui.label(lang.t(blocker.key()));
        });
        ui.add_space(8.0);
    }

    /// What is missing between a device that offers ADB and this computer,
    /// with the button that solves it. Returns whether there was anything.
    pub(crate) fn adb_notice(&mut self, ui: &mut Ui, snapshot: &Snapshot) -> bool {
        let lang = self.lang;
        let Some(blocker) = snapshot.sideload_access() else {
            return false;
        };
        let Some(title) = adb_title(blocker) else {
            return false;
        };
        notice(ui, Tone::Amber, icon::PLUG, |ui| {
            ui.label(bold(lang.t(title)));
            ui.label(lang.t(blocker.key()));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                // The buttons bring their own colors.
                ui.visuals_mut().override_text_color = None;
                if blocker == SideloadBlocker::NoAdb && !self.adb_progress(ui) {
                    if self.adb_downloadable() {
                        let text = lang.t("gui.adb.download");
                        if button(ui, Look::Filled, icon::DOWNLOAD, text).clicked() {
                            self.offer_adb();
                        }
                    } else {
                        let text = lang.t("gui.tools.start_adb");
                        if button(ui, Look::Filled, icon::PLUG, text)
                            .on_hover_text(lang.t("gui.tools.start_adb_hint"))
                            .clicked()
                        {
                            self.send(Command::StartAdb);
                        }
                    }
                }
                if button(ui, Look::Tonal, icon::BOOK, lang.t("gui.open_guide")).clicked() {
                    self.open_guide("adb-sideload");
                }
            });
        });
        ui.add_space(8.0);
        true
    }

    fn package_card(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let scheme = colors(ui);
        let busy = snapshot.state.is_busy();
        let Some(package) = snapshot.sideload.as_deref() else {
            card(ui, scheme.card(), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    let (back, front) = (scheme.tertiary_container, scheme.on_tertiary_container);
                    cookie(ui, 76.0, icon::SIDELOAD, back, front);
                    ui.add_space(4.0);
                    ui.label(bold(lang.t("gui.sideload.choose_title")).size(17.0));
                    ui.weak(lang.t("gui.sideload.choose_about"));
                    ui.add_space(6.0);
                    let text = lang.t("gui.sideload.choose");
                    let size = vec2(180.0, 42.0);
                    if sized_button(ui, size, !busy, Look::Filled, icon::FOLDER, text).clicked() {
                        self.files.ask(Purpose::Package);
                    }
                    ui.add_space(10.0);
                });
            });
            return;
        };
        group(ui, lang.t("gui.sideload.package"), |ui| {
            ui.horizontal(|ui| {
                let (change, clear) = (lang.t("gui.sideload.change"), lang.t("gui.sideload.clear"));
                if button_if(ui, !busy, Look::Tonal, icon::FOLDER, change).clicked() {
                    self.files.ask(Purpose::Package);
                }
                if !busy && icon_button(ui, icon::CLOSE, clear).clicked() {
                    self.send(Command::ForgetPackage);
                }
                let path = package.path.display().to_string();
                truncated(ui, bold(package.file_name()), &path);
            });
            let target = snapshot.target();
            package_facts(ui, lang, package, target.as_ref());
            // Without a device there is nothing to compare yet.
            if let Some(fit) = snapshot.sideload_fit()
                && snapshot.device.is_some()
            {
                fit_line(ui, lang, package, target.as_ref(), fit);
            }
        });
    }

    fn install_logs(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, lang.t("gui.sideload.logs"), |ui| {
            let mut save = self.settings.install_logs;
            if switch(ui, &mut save, lang.t("gui.settings.install_logs")).changed() {
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| s.install_logs = save);
            }
            ui.weak(lang.t("gui.sideload.logs_about"));
            ui.horizontal_wrapped(|ui| {
                let recovery = snapshot
                    .device
                    .as_ref()
                    .is_some_and(|d| d.mode == ConnectionMode::Recovery);
                let ready = recovery && snapshot.sideload_access().is_none();
                let text = lang.t("gui.sideload.pull");
                if button_if(ui, ready, Look::Tonal, icon::DOWNLOAD, text)
                    .on_hover_text(lang.t("gui.sideload.pull_hint"))
                    .on_disabled_hover_text(lang.t("gui.sideload.pull_why"))
                    .clicked()
                {
                    self.send(Command::PullLogs);
                }
                if let Some(folder) = &snapshot.install_logs {
                    let text = lang.t("gui.sideload.open_logs");
                    if button(ui, Look::Tonal, icon::FOLDER, text)
                        .on_hover_text(folder.display().to_string())
                        .clicked()
                    {
                        self.open_folder(folder);
                    }
                }
            });
        });
    }

    /// What is going to happen, for who has never done it.
    fn sideload_steps(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if self.settings.advanced {
            return;
        }
        group(ui, lang.t("gui.sideload.how"), |ui| {
            for (index, key) in [
                "gui.sideload.how_choose",
                "gui.sideload.how_confirm",
                "gui.sideload.how_restart",
                "gui.sideload.how_logs",
            ]
            .into_iter()
            .enumerate()
            {
                ui.label(format!("{}. {}", index + 1, lang.t(key)));
            }
            let text = lang.t("gui.open_guide");
            if button(ui, Look::Text, icon::BOOK, text).clicked() {
                self.open_guide("adb-sideload");
            }
        });
    }

    /// The bar below the page. From right to left.
    pub(crate) fn sideload_actions(&mut self, ui: &mut Ui, height: f32) {
        let lang = self.lang;
        let blocker = self.snapshot.sideload_blocker();
        let text = lang.t("gui.sideload.install");
        let size = vec2(150.0, height);
        let ready = blocker.is_none();
        let install = sized_button(ui, size, ready, Look::Filled, icon::SEND, text)
            .on_hover_text(lang.t("gui.sideload.install_hint"))
            .on_disabled_hover_text(blocker.map_or("", |b| lang.t(b.key())));
        if install.clicked() {
            self.ask_to_install();
        }
        let idle = !self.state().is_busy();
        let text = lang.t("gui.sideload.choose");
        let size = vec2(110.0, height);
        let choose = sized_button(ui, size, idle, Look::Tonal, icon::FOLDER, text)
            .on_disabled_hover_text(lang.t("gui.why.busy"));
        if choose.clicked() {
            self.files.ask(Purpose::Package);
        }
    }

    pub(crate) fn sideload_hint(&self) -> Option<&'static str> {
        match self.snapshot.sideload_blocker() {
            Some(SideloadBlocker::Busy) => None,
            // The notice on the page has the rest.
            Some(blocker) => Some(self.lang.t(adb_title(blocker).unwrap_or(blocker.key()))),
            None => Some(self.lang.t("gui.sideload.ready")),
        }
    }
}

/// Title of the notice about ADB, for the reasons that have one.
const fn adb_title(blocker: SideloadBlocker) -> Option<&'static str> {
    match blocker {
        SideloadBlocker::NoAdb => Some("gui.adb.needed"),
        SideloadBlocker::AdbHidden => Some("gui.adb.hidden"),
        _ => None,
    }
}

/// What the package says about itself.
pub(crate) fn package_facts(
    ui: &mut Ui,
    lang: Lang,
    package: &OtaPackage,
    target: Option<&Target>,
) {
    let unknown = lang.t("gui.unavailable");
    Grid::new("package")
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            row(ui, lang.t("gui.firmware.size"), lang.bytes(package.len));
            let devices = package.origin.made_for(target);
            let devices = if devices.is_empty() {
                unknown.to_owned()
            } else {
                devices
            };
            row(ui, lang.t("cli.devices"), devices);
            if let Some(build) = &package.build {
                row(ui, lang.t("cli.build"), build.as_str());
            }
            if let Some(patch) = &package.security_patch {
                row(ui, lang.t("device.security_patch"), patch.as_str());
            }
        });
    if package.wipes {
        toned(ui, Tone::Amber, icon::WARNING, lang.t("cli.wipes"));
    }
    if !package.signed {
        toned(ui, Tone::Grey, icon::INFO, lang.t("cli.unsigned"));
    }
}

pub(crate) fn fit_line(
    ui: &mut Ui,
    lang: Lang,
    package: &OtaPackage,
    target: Option<&Target>,
    fit: Fit,
) {
    let (tone, mark) = fit_look(fit);
    let devices = package.origin.made_for(target);
    toned(
        ui,
        tone,
        mark,
        &lang.tf(fit.key(), &[("devices", &devices)]),
    );
}
