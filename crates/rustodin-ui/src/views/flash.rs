//! The main page: device, slots, firmware and compatibility.

use std::sync::Arc;

use eframe::egui::{
    Align, Button, CornerRadius, Frame, Grid, Id, Label, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Ui, vec2,
};
use rustodin_app::{SlotView, Snapshot, StepOutcome};
use rustodin_core::{DeviceFact, DeviceProfile, FirmwareFact, FirmwareKind, Slot, format};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::Integrity;
use rustodin_validator::{Check, CheckId, Exception, Outcome, Report, Verdict};

use super::sideload::fit_look;
use crate::files::Purpose;
use crate::gui::{Page, Rustodin};
use crate::motion::{self, Spring};
use crate::theme::{Tone, bold, colors};
use crate::widgets::{
    Look, button, button_if, card, cookie, fact_label, group, icon, icon_button, notice, origin,
    row, speed_graph, tinted, toned, truncated, turning, two_lines,
};
use crate::worker::Command;

pub(crate) const fn verdict_look(verdict: Verdict) -> (Tone, &'static str) {
    match verdict {
        Verdict::Compatible => (Tone::Green, icon::OK),
        Verdict::Attention => (Tone::Amber, icon::WARNING),
        Verdict::Incompatible => (Tone::Red, icon::FAIL),
        Verdict::NotVerified => (Tone::Grey, icon::UNKNOWN),
    }
}

const fn outcome_look(outcome: Outcome) -> (Tone, &'static str) {
    match outcome {
        Outcome::Pass => (Tone::Green, icon::OK),
        Outcome::Attention => (Tone::Amber, icon::WARNING),
        Outcome::Fail => (Tone::Red, icon::FAIL),
        Outcome::Unknown => (Tone::Grey, icon::UNKNOWN),
    }
}

pub(crate) const fn step_look(outcome: StepOutcome) -> (Tone, &'static str) {
    match outcome {
        StepOutcome::Passed => (Tone::Green, icon::OK),
        StepOutcome::Attention => (Tone::Amber, icon::WARNING),
        StepOutcome::Failed => (Tone::Red, icon::FAIL),
        StepOutcome::NeedsHardware => (Tone::Grey, icon::PHONE),
    }
}

/// Height of a slot.
const ROW: f32 = 34.0;
/// Width of the button of a slot.
const SLOT: f32 = 96.0;

impl Rustodin {
    pub(crate) fn flash_page(&mut self, ui: &mut Ui) {
        let snapshot = Arc::clone(&self.snapshot);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.hero(ui, &snapshot);
            ui.add_space(6.0);
            if snapshot.state.is_busy() {
                self.operation_panel(ui, &snapshot);
                ui.add_space(6.0);
            }
            self.slots(ui, &snapshot);
            if snapshot.firmware.is_empty() {
                return;
            }
            ui.add_space(6.0);
            if ui.available_width() > 620.0 {
                ui.columns_const(|[left, right]| {
                    self.firmware_summary(left, &snapshot);
                    self.compatibility(right, &snapshot);
                });
            } else {
                self.compatibility(ui, &snapshot);
                ui.add_space(6.0);
                self.firmware_summary(ui, &snapshot);
            }
        });
    }

    /// The connected device, or what to do about its absence.
    pub(crate) fn hero(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        const HEIGHT: f32 = 58.0;
        let lang = self.lang;
        let scheme = colors(ui);
        let Some(device) = snapshot.device.as_deref() else {
            return card(ui, scheme.card(), |ui| self.no_device(ui, snapshot));
        };
        let ink = scheme.on_primary_container;
        card(ui, scheme.primary_container, |ui| {
            let size = vec2(ui.available_width(), HEIGHT);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                // Only when it works. The Device page explains why it does not.
                if self.restart_blocker(snapshot).is_ok() {
                    self.restart_button(ui, snapshot);
                }
                let size = vec2(ui.available_width(), HEIGHT);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    let (title, below) = names(lang, device);
                    let from = motion::mark(ui);
                    let shape = cookie(ui, HEIGHT, icon::PHONE, scheme.primary, scheme.on_primary);
                    let jump = motion::pop(ui.ctx(), Id::unique("hero"), &title);
                    motion::zoom_since(ui, from, shape.center(), jump);
                    ui.add_space(4.0);
                    two_lines(ui, &title, 20.0, &below, ink);
                });
            });
            // In Download Mode there is usually nothing more to say.
            let facts: Vec<(DeviceFact, &str)> =
                [DeviceFact::Bootloader, DeviceFact::BootloaderRevision]
                    .into_iter()
                    .filter_map(|fact| Some((fact, device.text(fact)?)))
                    .collect();
            if !facts.is_empty() {
                ui.visuals_mut().override_text_color = Some(ink);
                ui.horizontal_wrapped(|ui| {
                    for (fact, value) in facts {
                        let key = if fact == DeviceFact::Bootloader {
                            "gui.device.installed"
                        } else {
                            fact.key()
                        };
                        fact_label(ui, lang.t(key), value);
                        ui.add_space(8.0);
                    }
                });
            }
        });
    }

    /// Partition, speed and time left. The totals are at the top.
    pub(crate) fn operation_panel(&self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, self.operation_title(), |ui| {
            let Some(progress) = &self.progress else {
                ui.horizontal(|ui| {
                    turning(ui, 20.0);
                    ui.label(lang.t(snapshot.state.key()));
                });
                return;
            };
            Grid::new("operation")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    if let Some(item) = &progress.item {
                        let position = progress
                            .position
                            .map(|(index, count)| format!("  ({}/{count})", index + 1))
                            .unwrap_or_default();
                        row(
                            ui,
                            lang.t("gui.operation.item"),
                            bold(format!("{item}{position}")),
                        );
                    }
                    let amount = if progress.approximate {
                        lang.bytes(progress.done)
                    } else {
                        let total = lang.bytes(progress.total);
                        format!("{} / {total}", lang.bytes(progress.done))
                    };
                    row(ui, lang.t("gui.operation.amount"), amount);
                    if let Some(speed) = progress.bytes_per_second {
                        row(
                            ui,
                            lang.t("gui.operation.speed"),
                            format!("{}/s", lang.bytes(speed as u64)),
                        );
                    }
                    // The end of an estimate cannot be estimated.
                    if !progress.approximate {
                        let left = progress
                            .remaining
                            .map_or_else(|| "—".to_owned(), format::clock);
                        row(ui, lang.t("gui.operation.left"), left);
                    }
                });
            if progress.samples.len() > 1 {
                speed_graph(ui, &progress.samples, lang.t("gui.operation.graph"));
            }
            if snapshot.state.is_critical() {
                toned(
                    ui,
                    Tone::Amber,
                    icon::WARNING,
                    lang.t("gui.operation.do_not_disconnect"),
                );
            }
        });
    }

    fn slots(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let busy = snapshot.state.is_busy();
        group(ui, lang.t("gui.slots.title"), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                // Measured once, so that no row can push the next one wider.
                let width = ui.available_width();
                for slot in Slot::ALL {
                    self.slot_row(ui, width, snapshot, slot);
                }
                ui.horizontal_wrapped(|ui| {
                    let text = lang.t("gui.slots.open_files");
                    if button(ui, Look::Tonal, icon::FOLDER, text)
                        .on_hover_text(lang.t("gui.slots.open_files_hint"))
                        .clicked()
                    {
                        self.files.ask(Purpose::LoadFiles);
                    }
                    let text = lang.t("gui.slots.open_folder");
                    if button(ui, Look::Tonal, icon::FOLDER, text)
                        .on_hover_text(lang.t("gui.slots.open_folder_hint"))
                        .clicked()
                    {
                        self.files.ask(Purpose::LoadFolder);
                    }
                    ui.weak(lang.t("gui.slots.drop"));
                });
            });
            made_for(ui, lang, snapshot);
            for package in &snapshot.firmware.extras {
                let text = lang.tf("gui.slots.extra", &[("file", &package.file_name())]);
                toned(ui, Tone::Amber, icon::WARNING, &text);
            }
        });
    }

    fn slot_row(&mut self, ui: &mut Ui, width: f32, snapshot: &Snapshot, slot: Slot) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = ROW;
            let view = snapshot.slot(slot);
            let name = Button::new(bold(slot.label())).min_size(vec2(SLOT, ROW));
            let hint = lang.t(slot_hint(slot));
            let mut choose = ui.add(name).on_hover_text(hint).clicked();
            let others: Vec<_> = snapshot
                .firmware
                .duplicates
                .iter()
                .filter(|(s, _)| *s == slot)
                .collect();
            let gap = ui.spacing().item_spacing.x;
            let mut width = width - SLOT - gap;
            if view.is_some() {
                width -= ROW + gap;
            }
            if !others.is_empty() {
                width -= 50.0 + gap;
            }
            choose |= self.slot_field(ui, width, view.as_ref());
            if choose {
                self.files.ask(Purpose::Assign(slot));
            }
            if !others.is_empty() {
                ui.menu_button(format!("+{}", others.len()), |ui| {
                    ui.weak(lang.t("gui.slots.alternatives"));
                    for (_, package) in others {
                        if ui.button(package.file_name()).clicked() {
                            self.send(Command::UseAlternative(slot, package.path.clone()));
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(lang.t("gui.slots.alternatives"));
            }
            if view.is_some() {
                let name = lang.tf("gui.slots.clear", &[("slot", slot.label())]);
                if icon_button(ui, icon::CLOSE, &name).clicked() {
                    self.send(Command::Clear(slot));
                }
            }
        });
    }

    /// Returns whether the user wants to choose a file for an empty slot.
    fn slot_field(&self, ui: &mut Ui, width: f32, view: Option<&SlotView>) -> bool {
        const INSIDE: f32 = ROW - 10.0;
        let lang = self.lang;
        let scheme = colors(ui);
        let (tone, mark) = match view.map(|v| &v.integrity) {
            None => (Tone::Grey, ""),
            Some(Integrity::NotChecked) => (Tone::Grey, icon::UNKNOWN),
            Some(Integrity::Verified { .. }) => (Tone::Green, icon::OK),
            Some(Integrity::NoChecksum) => (Tone::Amber, icon::WARNING),
            Some(Integrity::Mismatch { .. }) => (Tone::Red, icon::FAIL),
        };
        let stroke = if tone == Tone::Red {
            Stroke::new(2.0, tone.ink(scheme))
        } else {
            Stroke::NONE
        };
        let drawn = Frame::new()
            .fill(scheme.field())
            .stroke(stroke)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(12, 5))
            .show(ui, |ui| {
                ui.set_width(width - 24.0);
                ui.set_height(INSIDE);
                ui.spacing_mut().interact_size.y = INSIDE;
                ui.horizontal(|ui| {
                    let Some(view) = view else {
                        let text = RichText::new(lang.t("gui.slots.empty")).weak();
                        ui.add(Label::new(text).selectable(false).truncate());
                        return;
                    };
                    ui.label(tinted(mark, tone.ink(scheme)));
                    if view.kind == FirmwareKind::HomeCsc {
                        ui.label(bold(view.kind.label()).size(11.0));
                    }
                    let details = format!(
                        "{}\n{} · {}{}\n{}",
                        view.path.display(),
                        view.kind,
                        lang.bytes(view.len),
                        view.version
                            .as_ref()
                            .map(|v| format!(" · {v}"))
                            .unwrap_or_default(),
                        lang.t(integrity_key(&view.integrity)),
                    );
                    truncated(ui, view.file_name.as_str(), &details);
                });
            });
        view.is_none() && drawn.response.interact(Sense::click()).clicked()
    }

    fn firmware_summary(&self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let set = &snapshot.firmware;
        group(ui, lang.t("gui.firmware.title"), |ui| {
            Grid::new("firmware-summary")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    for fact in FirmwareFact::ALL {
                        ui.weak(lang.t(fact.key()));
                        match snapshot.firmware_fact(*fact) {
                            Some(value) => {
                                ui.horizontal(|ui| {
                                    let room = ui.available_width() - 18.0;
                                    ui.scope(|ui| {
                                        ui.set_max_width(room);
                                        truncated(ui, value.value.as_str(), &value.value);
                                    });
                                    origin(ui, lang, value);
                                });
                            }
                            None => {
                                ui.weak(lang.t("gui.unavailable"));
                            }
                        }
                        ui.end_row();
                    }
                    row(ui, lang.t("gui.firmware.size"), lang.bytes(set.total_len()));
                    let expanded = set.expanded_len().map_or_else(
                        || lang.t("gui.unavailable").to_owned(),
                        |len| lang.bytes(len),
                    );
                    row(ui, lang.t("gui.firmware.expanded"), expanded);
                    let count: usize = set.packages().map(|(_, p)| p.flashable().count()).sum();
                    let names: Vec<&str> = set
                        .packages()
                        .flat_map(|(_, p)| p.flashable().map(|i| i.name.as_str()))
                        .collect();
                    row(ui, lang.t("gui.firmware.images"), count.to_string())
                        .on_hover_text(names.join("\n"));
                });
            if set.erases_data() {
                toned(
                    ui,
                    Tone::Amber,
                    icon::WARNING,
                    lang.t("gui.firmware.erases"),
                );
            } else {
                toned(ui, Tone::Grey, icon::INFO, lang.t("gui.firmware.keeps"));
            }
        });
    }

    fn compatibility(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, lang.t("gui.compatibility.title"), |ui| {
            let checked = snapshot
                .firmware
                .packages()
                .all(|(_, p)| p.integrity != Integrity::NotChecked);
            let Some(report) = snapshot.report.as_deref().filter(|_| checked) else {
                toned(
                    ui,
                    Tone::Grey,
                    icon::UNKNOWN,
                    lang.t("gui.compatibility.pending"),
                );
                return;
            };
            verdict_banner(ui, lang, report);
            ui.add_space(3.0);
            if report.exception == Some(Exception::CustomImage) {
                self.accept_button(ui, "gui.false_positive.button");
                ui.add_space(3.0);
            }
            for check in report.reasons() {
                self.check_line(ui, check);
            }
            self.unrecognized(ui, report);
            let passed: Vec<&Check> = report
                .checks
                .iter()
                .filter(|c| c.outcome == Outcome::Pass)
                .collect();
            let title = lang.tf(
                "gui.compatibility.passed",
                &[("count", &passed.len().to_string())],
            );
            ui.collapsing(title, |ui| {
                for check in passed {
                    self.check_line(ui, check);
                }
            });
            let text = lang.t("gui.compatibility.save");
            if button(ui, Look::Tonal, icon::SAVE, text).clicked() {
                self.files.ask(Purpose::Compatibility);
            }
        });
    }

    /// The way out for an official firmware that was not recognized. Every
    /// other reason to refuse a flash is final.
    fn unrecognized(&mut self, ui: &mut Ui, report: &Report) {
        let lang = self.lang;
        if report.exception == Some(Exception::UnrecognizedFirmware) {
            notice(ui, Tone::Red, icon::STOP_SIGN, |ui| {
                ui.label(lang.t("gui.unrecognized.offer"));
                ui.visuals_mut().override_text_color = None;
                self.accept_button(ui, "gui.unrecognized.button");
            });
            return;
        }
        let refused = |c: &Check| c.id == CheckId::Model && c.outcome == Outcome::Fail;
        if report.checks.iter().any(refused) {
            ui.weak(lang.t("gui.unrecognized.not_offered"));
        }
    }

    /// Opens the warnings about going on in spite of the analysis.
    fn accept_button(&mut self, ui: &mut Ui, text: &str) {
        let lang = self.lang;
        // The permission to write is asked for on the way.
        let blocker = self
            .accept_blocker()
            .filter(|code| *code != ErrorCode::SecNotAuthorized);
        let why = blocker
            .map(|code| format!("{code}: {}", code.text(lang).name))
            .unwrap_or_default();
        let look = Look::Solid(Tone::Red);
        let clicked = button_if(ui, blocker.is_none(), look, "", lang.t(text))
            .on_disabled_hover_text(why)
            .clicked();
        if clicked {
            self.ask_to_accept();
        }
    }

    fn check_line(&mut self, ui: &mut Ui, check: &Check) {
        let lang = self.lang;
        let (tone, mark) = outcome_look(check.outcome);
        ui.horizontal_top(|ui| {
            ui.label(tinted(mark, tone.ink(colors(ui))));
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(check.title(lang)));
                    if let Some(code) = check.code {
                        let link = Label::new(RichText::new(code.as_str()).underline())
                            .sense(Sense::click());
                        let hint = lang.t("gui.open_guide");
                        if ui.add(link).on_hover_text(hint).clicked() {
                            self.open_guide(code.guide());
                        }
                    }
                });
                ui.label(check.explanation(lang));
            });
        });
        ui.add_space(2.0);
    }

    /// Shown while files are being dragged over the window.
    pub(crate) fn drop_target(&self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Color32, FontId, LayerId, Order};
        let over = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let id = Id::unique("drop");
        let how = motion::switched(ctx, id, over, Spring::EFFECTS).clamp(0.0, 1.0);
        if how == 0.0 {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, id));
        let rect = ctx.content_rect();
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha((170.0 * how) as u8));
        let text = if self.state().is_busy() {
            "gui.why.busy"
        } else if self.page == Page::Sideload {
            "gui.sideload.drop_here"
        } else {
            "gui.slots.drop_here"
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            self.lang.t(text),
            FontId::proportional(24.0),
            Color32::WHITE.gamma_multiply(how),
        );
    }
}

/// The device that the files are for. Slots that say the same share a line.
fn made_for(ui: &mut Ui, lang: rustodin_core::Lang, snapshot: &Snapshot) {
    let mut lines: Vec<(SlotView, Vec<&str>)> = Vec::new();
    for view in Slot::ALL.into_iter().filter_map(|s| snapshot.slot(s)) {
        let label = view.slot.label();
        let same = |(other, _): &&mut (SlotView, Vec<&str>)| {
            other.fit == view.fit && other.made_for == view.made_for
        };
        match lines.iter_mut().find(same) {
            Some((_, slots)) => slots.push(label),
            None => lines.push((view, vec![label])),
        }
    }
    for (view, slots) in &lines {
        let key = if view.made_for.is_empty() {
            "gui.slots.made_for_unknown"
        } else {
            "gui.slots.made_for"
        };
        let args = [
            ("slots", slots.join(", ")),
            ("devices", view.made_for.clone()),
        ];
        let text = lang.tf(
            key,
            &args.each_ref().map(|(name, value)| (*name, value.as_str())),
        );
        let (tone, mark) = match view.fit {
            Some(fit) => fit_look(fit),
            None => (Tone::Blue, icon::INFO),
        };
        toned(ui, tone, mark, &text);
    }
}

pub(crate) fn verdict_banner(ui: &mut Ui, lang: rustodin_core::Lang, report: &Report) {
    let (tone, mark) = verdict_look(report.verdict);
    notice(ui, tone, mark, |ui| {
        ui.label(bold(lang.t(report.verdict.key())).size(15.0));
        ui.label(lang.t(report.verdict.meaning_key()));
    });
}

/// What the device is called, and what it is.
fn names(lang: rustodin_core::Lang, device: &DeviceProfile) -> (String, String) {
    let mode = lang.t(device.mode.key()).to_owned();
    let name = device.text(DeviceFact::MarketingName).map(str::to_owned);
    let model = device.model().map(|m| m.to_string());
    let codename = device.text(DeviceFact::Codename).map(str::to_owned);
    let mut known = [name, model, codename].into_iter().flatten();
    let title = known
        .next()
        .unwrap_or_else(|| lang.t("gui.strip.unknown_model").to_owned());
    let mut below: Vec<String> = known.collect();
    below.push(mode);
    (title, below.join(" · "))
}

const fn slot_hint(slot: Slot) -> &'static str {
    match slot {
        Slot::Bl => "gui.slots.bl",
        Slot::Ap => "gui.slots.ap",
        Slot::Cp => "gui.slots.cp",
        Slot::Csc => "gui.slots.csc",
        Slot::UserData => "gui.slots.userdata",
    }
}

pub(crate) const fn integrity_key(integrity: &Integrity) -> &'static str {
    match integrity {
        Integrity::NotChecked => "gui.integrity.not_checked",
        Integrity::Verified { .. } => "gui.integrity.verified",
        Integrity::Mismatch { .. } => "gui.integrity.mismatch",
        Integrity::NoChecksum => "gui.integrity.no_checksum",
    }
}
