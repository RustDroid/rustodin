//! The navigation on the left, the state on the top and the actions below.

use std::time::Duration;

use eframe::egui::{
    Align, Align2, FontId, Id, Label, Layout, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2,
};
use rustodin_core::{AppState, DeviceFact, format};
use rustodin_diagnostics::ErrorCode;

use crate::gui::{Page, Rustodin, part};
use crate::motion::{self, Spring};
use crate::theme::{PILL, Tone, bold, bold_font, colors};
use crate::widgets::{
    Look, button, button_if, card, chip, cookie_at, icon, icon_button, notice, sized_button,
    wavy_progress,
};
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
        AppState::Waiting => (Tone::Amber, icon::CLOCK),
        AppState::Flashing => (Tone::Blue, icon::FLASH),
        AppState::Completed => (Tone::Green, icon::OK),
        AppState::Failed | AppState::RecoveryRequired => (Tone::Red, icon::FAIL),
    }
}

const fn page_look(page: Page) -> (&'static str, &'static str) {
    match page {
        Page::Flash => (icon::FLASH, "gui.page.flash"),
        Page::Sideload => (icon::SIDELOAD, "gui.page.sideload"),
        Page::Device => (icon::PHONE, "gui.page.device"),
        Page::Firmware => (icon::FIRMWARE, "gui.page.firmware"),
        Page::Guide => (icon::BOOK, "gui.page.guide"),
        Page::Settings => (icon::GEAR, "gui.page.settings"),
    }
}

impl Rustodin {
    /// The rail: a pill marks the current page.
    pub(crate) fn navigation(&mut self, ui: &mut Ui) {
        const PILL_SIZE: [f32; 2] = [60.0, 32.0];
        let lang = self.lang;
        let scheme = colors(ui);
        let width = ui.available_width();
        if let Some(logo) = &self.logo {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 54.0), Sense::hover());
            let shape = Rect::from_center_size(rect.center(), vec2(50.0, 50.0));
            cookie_at(ui.painter(), shape, scheme.primary_container);
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let white = eframe::egui::Color32::WHITE;
            ui.painter()
                .image(logo.id(), shape.shrink(11.0), whole, white);
            ui.add_space(8.0);
        }
        for (index, page) in Page::ALL.into_iter().enumerate() {
            let (mark, key) = page_look(page);
            let text = lang.t(key);
            let active = self.page == page;
            let (rect, response) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, text));
            let how = motion::switched(ui.ctx(), response.id, active, Spring::SPATIAL);
            let jump = motion::pop(ui.ctx(), response.id, active);
            let painter = ui.painter();
            let place =
                Rect::from_center_size(pos2(rect.center().x, rect.top() + 18.0), PILL_SIZE.into());
            if how > 0.0 {
                let grown = eframe::egui::lerp(32.0..=PILL_SIZE[0], how);
                let pill = Rect::from_center_size(place.center(), vec2(grown, PILL_SIZE[1]));
                let color = scheme.secondary_container.gamma_multiply(how.min(1.0));
                painter.rect_filled(pill, PILL, color);
            } else if response.hovered() || response.has_focus() {
                painter.rect_filled(place, PILL, scheme.on_surface.gamma_multiply(0.08));
            }
            let (glyph, ink, font) = if active {
                let front = scheme.on_secondary_container;
                (mark.to_owned(), front, bold_font(12.0))
            } else {
                let font = FontId::proportional(12.0);
                (icon::outlined(mark), scheme.on_surface_variant, font)
            };
            let middle = Align2::CENTER_CENTER;
            let from = motion::mark(ui);
            painter.text(
                place.center(),
                middle,
                glyph,
                FontId::proportional(19.0),
                ink,
            );
            if active {
                motion::zoom_since(ui, from, place.center(), jump);
            }
            let below = pos2(rect.center().x, rect.top() + 44.0);
            let ink = if active { scheme.on_surface } else { ink };
            painter.text(below, middle, text, font, ink);
            if response.has_focus() {
                let line = eframe::egui::Stroke::new(2.0, scheme.on_surface);
                let kind = eframe::egui::StrokeKind::Outside;
                ui.painter().rect_stroke(place, PILL, line, kind);
            }
            let hint = format!("{text} ({})", shortcut(ui, &(index + 1).to_string()));
            if response.on_hover_text(hint).clicked() {
                self.page = page;
            }
        }
    }

    /// The name of the page and the state of everything.
    pub(crate) fn status_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let state = snapshot.state;
        ui.horizontal(|ui| {
            ui.set_height(38.0);
            let from = motion::mark(ui);
            let title = ui.label(bold(lang.t(page_look(self.page).1)).size(26.0));
            let (page, area) = (self.page as usize, title.rect.expand2(vec2(4.0, 6.0)));
            self.pages.drew(ui, part::TITLE, page, area, from);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (tone, mark) = state_look(state);
                let text = match (state, &self.last_report) {
                    (AppState::Completed, Some(report)) => crate::gui::result_word(report),
                    (AppState::Completed, None) => "PASS",
                    (AppState::Failed | AppState::RecoveryRequired, _) => "FAIL",
                    _ => lang.t(state.key()),
                };
                let tone = if text == "SENT" { Tone::Amber } else { tone };
                chip(ui, lang.t("gui.strip.status"), tone, mark, text)
                    .on_hover_text(lang.t(state.key()));

                // The state already says that there is no device.
                let device = snapshot.device.as_ref().map(|device| {
                    device
                        .model()
                        .map(|m| m.to_string())
                        .or_else(|| device.text(DeviceFact::MarketingName).map(str::to_owned))
                        .unwrap_or_else(|| lang.t("gui.strip.unknown_model").to_owned())
                });
                let label = lang.t("gui.strip.device");
                if let Some(device) = device {
                    chip(ui, label, Tone::Blue, icon::PHONE, &device);
                } else if let Some(brand) = &snapshot.other_brand {
                    let text = lang.tf("gui.strip.other_brand", &[("brand", brand)]);
                    chip(ui, label, Tone::Amber, icon::PHONE, &text);
                }
                if let Some(port) = &snapshot.port {
                    chip(ui, "ID:COM", Tone::Grey, icon::PLUG, port);
                }
            });
        });
        let ended = matches!(
            state,
            AppState::Completed | AppState::Failed | AppState::RecoveryRequired
        );
        if state.is_busy() || (ended && self.last_report.is_some()) {
            self.progress_card(ui, state);
        }
        if let Some(scenario) = snapshot.simulator {
            ui.add_space(4.0);
            let leave = notice(ui, Tone::Violet, icon::SIMULATE, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(lang.t("gui.simulator.on")));
                    ui.label(lang.t(scenario.key()));
                    ui.visuals_mut().override_text_color = None;
                    let text = lang.t("gui.simulator.leave");
                    button_if(ui, !state.is_busy(), Look::Tonal, "", text).clicked()
                })
                .inner
            });
            if leave {
                self.send(Command::Simulator(None));
            }
        }
        self.warning_bar(ui);
    }

    /// How far the operation is, on every page.
    fn progress_card(&mut self, ui: &mut Ui, state: AppState) {
        let lang = self.lang;
        let scheme = colors(ui);
        ui.add_space(4.0);
        let cancel = card(ui, scheme.card(), |ui| {
            let fraction = self.fraction();
            let approximate = self.progress.as_ref().is_some_and(|p| p.approximate);
            let cancel = ui
                .horizontal(|ui| {
                    let about = if approximate { "~" } else { "" };
                    let percent = format!("{about}{:.0}%", (fraction * 100.0).floor());
                    let name = format!("{}: {percent}", lang.t("gui.strip.progress"));
                    ui.label(bold(percent).size(24.0)).accessible_name(name);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(bold(self.operation_title()));
                        ui.weak(lang.t(state.key()));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cancel = self.can_cancel()
                            && button(ui, Look::Tonal, icon::STOP, lang.t("gui.action.cancel"))
                                .on_hover_text(lang.t("gui.action.cancel_hint"))
                                .clicked();
                        let elapsed = self
                            .progress
                            .as_ref()
                            .map(|p| p.elapsed)
                            .or_else(|| self.last_report.as_ref().map(|r| r.elapsed))
                            .unwrap_or(Duration::ZERO);
                        let mut time = format::clock(elapsed);
                        let left = self.progress.as_ref().and_then(|p| p.remaining);
                        if let Some(left) = left {
                            time.push_str(&format!("  −{}", format::clock(left)));
                        }
                        let name = format!("{}: {time}", lang.t("gui.strip.time"));
                        ui.label(bold(time)).accessible_name(name);
                        cancel
                    })
                    .inner
                })
                .inner;
            let color = match state {
                AppState::Completed => Tone::Green.solid(scheme).0,
                AppState::Failed | AppState::RecoveryRequired => Tone::Red.solid(scheme).0,
                _ => scheme.primary,
            };
            let id = Id::unique("progress");
            let smooth = motion::follow(ui.ctx(), id, fraction, Spring::SLOW_EFFECTS);
            wavy_progress(ui, smooth, state.is_busy(), color);
            cancel
        });
        if cancel {
            self.worker.cancel();
        }
    }

    fn warning_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let Some(warning) = &self.warning else { return };
        ui.add_space(4.0);
        let name = warning.code.text(lang).name;
        let code = warning.code;
        let (details, close) = notice(ui, Tone::Amber, icon::WARNING, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(code.as_str()));
                ui.label(name);
                ui.visuals_mut().override_text_color = None;
                let details = button(ui, Look::Tonal, "", lang.t("gui.details")).clicked();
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

    pub(crate) fn action_bar(&mut self, ui: &mut Ui) {
        const HEIGHT: f32 = 46.0;
        let lang = self.lang;
        let scheme = colors(ui);
        let hint = match self.page {
            Page::Sideload => self.sideload_hint(),
            _ if self.settings.advanced => None,
            _ => self.next_step().map(|key| lang.t(key)),
        };
        card(ui, scheme.card(), |ui| {
            // In a small window the hint goes above the buttons.
            let wide = ui.available_width() > 880.0;
            let show_hint = |ui: &mut Ui| {
                let Some(hint) = hint else { return };
                let ink = Tone::Amber.ink(scheme);
                ui.label(eframe::egui::RichText::new(icon::TIP).color(ink).size(17.0));
                ui.add(Label::new(hint).wrap());
            };
            if !wide && hint.is_some() {
                ui.horizontal(show_hint);
            }
            let size = vec2(ui.available_width(), HEIGHT);
            let layout = Layout::right_to_left(Align::Center);
            ui.allocate_ui_with_layout(size, layout, |ui| {
                if self.page == Page::Sideload {
                    self.sideload_actions(ui, HEIGHT);
                } else {
                    self.flash_actions(ui, HEIGHT);
                }
                if wide && hint.is_some() {
                    let size = vec2(ui.available_width(), HEIGHT);
                    let layout = Layout::left_to_right(Align::Center);
                    ui.allocate_ui_with_layout(size, layout, show_hint);
                }
            });
        });
    }

    /// From right to left, with the most important one at the end.
    fn flash_actions(&mut self, ui: &mut Ui, height: f32) {
        let lang = self.lang;
        let idle = !self.state().is_busy();
        let loaded = !self.snapshot.firmware.is_empty();
        let busy = lang.t("gui.why.busy");
        let reason = if idle {
            lang.t("gui.why.no_firmware")
        } else {
            busy
        };

        let blocker = self
            .start_blocker()
            .filter(|code| *code != ErrorCode::SecNotAuthorized);
        let why = match (blocker, self.next_step()) {
            (None, _) => String::new(),
            // Nothing is wrong yet.
            (Some(ErrorCode::SecBlocked), Some(step @ "gui.hint.analyze")) => {
                lang.t(step).to_owned()
            }
            (Some(code), _) => format!("{code}: {}", code.text(lang).name),
        };
        let text = lang.t("gui.action.start");
        let size = vec2(150.0, height);
        let start = sized_button(ui, size, blocker.is_none(), Look::Filled, icon::START, text)
            .on_hover_text(lang.t("gui.action.start_hint"))
            .on_disabled_hover_text(why);
        if start.clicked() {
            self.ask_to_start();
        }

        let size = vec2(110.0, height);
        if self.settings.simulator {
            let text = lang.t("gui.action.simulate");
            let ready = idle && loaded;
            let simulate = sized_button(ui, size, ready, Look::Tonal, icon::SIMULATE, text)
                .on_hover_text(lang.t("gui.action.simulate_hint"))
                .on_disabled_hover_text(reason);
            if simulate.clicked() {
                self.send(Command::DryRun);
            }
        }
        let text = lang.t("gui.action.analyze");
        let ready = idle && loaded;
        let analyze = sized_button(ui, size, ready, Look::Tonal, icon::ANALYZE, text)
            .on_hover_text(lang.t("gui.action.analyze_hint"))
            .on_disabled_hover_text(reason);
        if analyze.clicked() {
            self.send(Command::Analyze);
        }
        let text = lang.t("gui.action.reset");
        let reset = sized_button(ui, size, idle, Look::Text, icon::RESTART, text)
            .on_hover_text(lang.t("gui.action.reset_hint"))
            .on_disabled_hover_text(busy);
        if reset.clicked() {
            self.last_report = None;
            self.warning = None;
            self.progress = None;
            self.send(Command::Reset);
        }
    }

    /// Title for the panel of the running or last operation.
    pub(crate) fn operation_title(&self) -> &'static str {
        let state = self.state();
        let key = match &self.last_report {
            Some(report) if !state.is_busy() => report.operation.key(),
            _ if matches!(
                state,
                AppState::Identifying | AppState::LoadingFirmware | AppState::Validating
            ) =>
            {
                "gui.operation.files"
            }
            _ => self.started.key(),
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
