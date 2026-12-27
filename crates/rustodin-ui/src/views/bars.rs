//! The status strip at the top and the two bars at the bottom.

use std::time::Duration;

use eframe::egui::{Button, RichText, Ui, ViewportCommand, vec2};
use rustodin_core::{AppState, format};
use rustodin_storage::Operation;

use crate::gui::{Page, Rustodin};
use crate::theme::{Tone, bold};
use crate::widgets::{big_button, icon, icon_button, notice, status_field, status_field_with};
use crate::worker::Command;

pub(crate) const fn state_look(state: AppState) -> (Tone, &'static str) {
    match state {
        AppState::Disconnected => (Tone::Grey, icon::PLUG),
        AppState::Connected | AppState::Ready => (Tone::Blue, icon::OK),
        AppState::Identifying
        | AppState::LoadingFirmware
        | AppState::Validating
        | AppState::Simulating
        | AppState::Preparing
        | AppState::Verifying => (Tone::Violet, icon::SEARCH),
        AppState::Flashing => (Tone::Blue, icon::DOWN),
        AppState::Completed => (Tone::Green, icon::OK),
        AppState::Failed | AppState::RecoveryRequired => (Tone::Red, icon::FAIL),
    }
}

impl Rustodin {
    pub(crate) fn status_strip(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let snapshot = &self.snapshot;
        let state = snapshot.state;
        let gap = ui.spacing().item_spacing.x;
        let unit = (ui.available_width() - 4.0 * gap) / 10.0;

        ui.horizontal(|ui| {
            let connected = snapshot.port.is_some();
            let (tone, mark) = if connected {
                (Tone::Blue, icon::PLUG)
            } else {
                (Tone::Grey, icon::PLUG)
            };
            let port = snapshot
                .port
                .clone()
                .unwrap_or_else(|| lang.t("gui.strip.no_port").to_owned());
            status_field(ui, unit * 1.8, "ID:COM", tone, mark, &port);

            let model = snapshot.device.as_ref().map(|device| {
                device.model().map_or_else(
                    || lang.t("gui.strip.unknown_model").to_owned(),
                    |m| m.to_string(),
                )
            });
            let tone = if model.is_some() {
                Tone::Blue
            } else {
                Tone::Grey
            };
            let model = model.unwrap_or_else(|| lang.t("state.disconnected").to_owned());
            status_field(
                ui,
                unit * 2.2,
                lang.t("gui.strip.device"),
                tone,
                icon::PHONE,
                &model,
            );

            let (tone, mark) = state_look(state);
            let text = match state {
                AppState::Completed => "PASS",
                AppState::Failed | AppState::RecoveryRequired => "FAIL",
                _ => lang.t(state.key()),
            };
            status_field(ui, unit * 2.2, lang.t("gui.strip.status"), tone, mark, text)
                .on_hover_text(lang.t(state.key()));

            let fraction =
                self.progress
                    .as_ref()
                    .and_then(|p| p.fraction())
                    .unwrap_or(match state {
                        AppState::Completed => 1.0,
                        _ => 0.0,
                    });
            let percent = format!("{:.0}%", (fraction * 100.0).floor());
            let tone = if state == AppState::Completed {
                Tone::Green
            } else {
                tone
            };
            status_field_with(
                ui,
                unit * 2.2,
                lang.t("gui.strip.progress"),
                tone,
                "",
                &percent,
                Some(fraction),
            );

            let elapsed = self
                .progress
                .as_ref()
                .map(|p| p.elapsed)
                .or_else(|| self.last_report.as_ref().map(|r| r.elapsed))
                .unwrap_or(Duration::ZERO);
            let mut time = format::clock(elapsed);
            if let Some(remaining) = self.progress.as_ref().and_then(|p| p.remaining) {
                time.push_str(&format!("  −{}", format::clock(remaining)));
            }
            status_field(
                ui,
                ui.available_width(),
                lang.t("gui.strip.time"),
                Tone::Grey,
                icon::CLOCK,
                &time,
            );
        });

        if let Some(scenario) = snapshot.simulator {
            ui.add_space(3.0);
            let busy = state.is_busy();
            let leave = notice(ui, Tone::Violet, icon::SIMULATE, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(lang.t("gui.simulator.on")));
                    ui.label(lang.t(scenario.key()));
                    ui.visuals_mut().override_text_color = None;
                    ui.add_enabled(!busy, Button::new(lang.t("gui.simulator.leave")))
                        .clicked()
                })
                .inner
            });
            if leave {
                self.send(Command::Simulator(None));
            }
        }
        self.warning_bar(ui);
    }

    fn warning_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let Some(warning) = &self.warning else { return };
        ui.add_space(3.0);
        let name = warning.code.text(lang).name;
        let code = warning.code;
        let (details, close) = notice(ui, Tone::Amber, icon::WARNING, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(code.as_str()));
                ui.label(name);
                ui.visuals_mut().override_text_color = None;
                let details = ui.button(lang.t("gui.details")).clicked();
                let close = icon_button(ui, icon::CLOSE, lang.t("gui.close")).clicked();
                (details, close)
            })
            .inner
        });
        if details && let Some(warning) = self.warning.clone() {
            self.dialogs.push(crate::dialogs::Dialog::Problem(warning));
        }
        if details || close {
            self.warning = None;
        }
    }

    pub(crate) fn navigation(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let pages = [
            (Page::Flash, icon::DOWN, "gui.page.flash", 1),
            (Page::Device, icon::PHONE, "gui.page.device", 2),
            (Page::Firmware, icon::FOLDER, "gui.page.firmware", 3),
            (Page::Guide, icon::BOOK, "gui.page.guide", 4),
            (Page::Settings, icon::GEAR, "gui.page.settings", 5),
        ];
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - 4.0 * gap) / 5.0;
        ui.horizontal(|ui| {
            for (page, mark, key, number) in pages {
                let text = format!("{mark}  {}", lang.t(key));
                let active = self.page == page;
                let label = if active {
                    bold(text)
                } else {
                    RichText::new(text)
                };
                let button = Button::selectable(active, label)
                    .frame_when_inactive(true)
                    .min_size(vec2(width, 26.0));
                let hint = format!("{} ({})", lang.t(key), shortcut(ui, &number.to_string()));
                if ui.add(button).on_hover_text(hint).clicked() {
                    self.page = page;
                }
            }
        });
    }

    pub(crate) fn action_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if !self.settings.advanced
            && let Some(hint) = self.next_step()
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icon::TIP).color(Tone::Amber.ink(ui.visuals().dark_mode)));
                ui.label(bold(lang.t("gui.hint.title")));
                ui.label(lang.t(hint));
            });
            ui.add_space(2.0);
        }
        let state = self.state();
        let idle = !state.is_busy();
        let loaded = !self.snapshot.firmware.is_empty();
        let gap = ui.spacing().item_spacing.x;
        let size = vec2((ui.available_width() - 4.0 * gap) / 5.0, 34.0);
        let nothing = lang.t("gui.why.no_firmware");
        let busy = lang.t("gui.why.busy");
        let reason = if idle { nothing } else { busy };

        ui.horizontal(|ui| {
            if self.can_cancel() {
                let text = format!("{}  {}", icon::STOP, lang.t("gui.action.cancel"));
                if big_button(ui, size, true, None, &text)
                    .on_hover_text(lang.t("gui.action.cancel_hint"))
                    .clicked()
                {
                    self.worker.cancel();
                }
            } else {
                let text = format!("{}  {}", icon::SEARCH, lang.t("gui.action.analyze"));
                let button = big_button(ui, size, idle && loaded, None, &text)
                    .on_hover_text(lang.t("gui.action.analyze_hint"))
                    .on_disabled_hover_text(reason);
                if button.clicked() {
                    self.send(Command::Analyze);
                }
            }

            let text = format!("{}  {}", icon::SIMULATE, lang.t("gui.action.simulate"));
            let button = big_button(ui, size, idle && loaded, None, &text)
                .on_hover_text(lang.t("gui.action.simulate_hint"))
                .on_disabled_hover_text(reason);
            if button.clicked() {
                self.send(Command::DryRun);
            }

            let blocker = self.start_blocker();
            let text = format!("{}  {}", icon::START, lang.t("gui.action.start"));
            let why = blocker
                .map(|code| format!("{code}: {}", code.text(lang).name))
                .unwrap_or_default();
            let button = big_button(ui, size, blocker.is_none(), Some(Tone::Blue), &text)
                .on_hover_text(lang.t("gui.action.start_hint"))
                .on_disabled_hover_text(why);
            if button.clicked() {
                self.ask_to_start();
            }

            let text = format!("{}  {}", icon::RESET, lang.t("gui.action.reset"));
            let button = big_button(ui, size, idle, None, &text)
                .on_hover_text(lang.t("gui.action.reset_hint"))
                .on_disabled_hover_text(busy);
            if button.clicked() {
                self.last_report = None;
                self.warning = None;
                self.progress = None;
                self.send(Command::Reset);
            }

            let text = format!("{}  {}", icon::CLOSE, lang.t("gui.action.exit"));
            let button = big_button(ui, size, !state.is_critical(), None, &text)
                .on_disabled_hover_text(lang.t("gui.why.writing"));
            if button.clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }

    /// Title for the panel of the running or last operation.
    pub(crate) fn operation_title(&self) -> &'static str {
        let key = match (&self.last_report, self.is_simulated()) {
            (Some(report), _) if !self.state().is_busy() => report.operation.key(),
            (_, true) if self.state() == AppState::Simulating => Operation::DryRun.key(),
            (_, true) => Operation::SimulatedFlash.key(),
            _ => Operation::Flash.key(),
        };
        self.lang.t(key)
    }
}

/// `Ctrl+1` or `⌘1`, as the system writes it.
pub(crate) fn shortcut(ui: &Ui, key: &str) -> String {
    if ui.ctx().os().is_mac() {
        format!("Cmd+{key}")
    } else {
        format!("Ctrl+{key}")
    }
}
