//! The main page: device, slots, firmware and compatibility.

use std::sync::Arc;

use eframe::egui::{Button, Grid, Label, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
use rustodin_app::{SlotView, Snapshot, StepOutcome};
use rustodin_core::{DeviceFact, FirmwareFact, FirmwareKind, Slot, format};
use rustodin_firmware::Integrity;
use rustodin_validator::{Check, CheckId, Outcome, Report, Verdict};

use crate::dialogs::Dialog;
use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::widgets::{
    group, icon, icon_button, is_dark, notice, origin, row, speed_graph, tinted, toned, truncated,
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
const ROW: f32 = 26.0;

impl Rustodin {
    pub(crate) fn flash_page(&mut self, ui: &mut Ui) {
        let snapshot = Arc::clone(&self.snapshot);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.device_summary(ui, &snapshot);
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

    fn device_summary(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let unavailable = lang.t("gui.unavailable");
        let device = snapshot.device.as_deref();
        let text = |fact| {
            device
                .and_then(|d| d.text(fact))
                .unwrap_or(unavailable)
                .to_owned()
        };
        group(ui, lang.t("gui.device.title"), |ui| {
            if device.is_none() {
                return self.no_device(ui, snapshot);
            }
            // One pair of values for each row in the smallest window.
            let narrow = ui.available_width() < 500.0;
            Grid::new("device-summary")
                .num_columns(if narrow { 2 } else { 4 })
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let label = |ui: &mut Ui, key: &str| ui.weak(lang.t(key));
                    label(ui, "device.model");
                    ui.label(bold(text(DeviceFact::Model)));
                    if narrow {
                        ui.end_row();
                    }
                    label(ui, "gui.device.connection");
                    let mode = device.map(|d| d.mode).unwrap_or_default();
                    ui.label(lang.t(mode.key()));
                    ui.end_row();
                    label(ui, "gui.device.installed");
                    ui.label(text(DeviceFact::Bootloader));
                    if narrow {
                        ui.end_row();
                    }
                    label(ui, "device.bootloader_revision");
                    ui.label(text(DeviceFact::BootloaderRevision));
                    ui.end_row();
                });
            // Only when it works. The Device page explains why it does not.
            if self.restart_blocker(snapshot).is_ok() {
                self.restart_button(ui, snapshot);
            }
        });
    }

    /// Partition, speed and time left. The totals are in the status strip.
    fn operation_panel(&self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, self.operation_title(), |ui| {
            let Some(progress) = &self.progress else {
                ui.horizontal(|ui| {
                    ui.spinner();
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
                    let amount = format!(
                        "{} / {}",
                        lang.bytes(progress.done),
                        lang.bytes(progress.total)
                    );
                    row(ui, lang.t("gui.operation.amount"), amount);
                    if let Some(speed) = progress.bytes_per_second {
                        row(
                            ui,
                            lang.t("gui.operation.speed"),
                            format!("{}/s", lang.bytes(speed as u64)),
                        );
                    }
                    let left = progress
                        .remaining
                        .map_or_else(|| "—".to_owned(), format::clock);
                    row(ui, lang.t("gui.operation.left"), left);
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
                    let files = format!("{} {}", icon::FOLDER, lang.t("gui.slots.open_files"));
                    if ui
                        .button(files)
                        .on_hover_text(lang.t("gui.slots.open_files_hint"))
                        .clicked()
                    {
                        self.files.ask(Purpose::LoadFiles);
                    }
                    let folder = format!("{} {}", icon::FOLDER, lang.t("gui.slots.open_folder"));
                    if ui
                        .button(folder)
                        .on_hover_text(lang.t("gui.slots.open_folder_hint"))
                        .clicked()
                    {
                        self.files.ask(Purpose::LoadFolder);
                    }
                    ui.weak(lang.t("gui.slots.drop"));
                });
            });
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
            let button = Button::new(bold(slot.label())).min_size(vec2(88.0, ROW));
            let hint = lang.t(slot_hint(slot));
            if ui.add(button).on_hover_text(hint).clicked() {
                self.files.ask(Purpose::Assign(slot));
            }
            let others: Vec<_> = snapshot
                .firmware
                .duplicates
                .iter()
                .filter(|(s, _)| *s == slot)
                .collect();
            let gap = ui.spacing().item_spacing.x;
            let mut width = width - 88.0 - gap;
            if view.is_some() {
                width -= ROW + gap;
            }
            if !others.is_empty() {
                width -= 34.0 + gap;
            }
            self.slot_field(ui, width, view.as_ref());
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

    fn slot_field(&self, ui: &mut Ui, width: f32, view: Option<&SlotView>) {
        let lang = self.lang;
        let dark = is_dark(ui);
        let border = ui.visuals().widgets.noninteractive.bg_stroke;
        let (tone, mark) = match view.map(|v| &v.integrity) {
            None => (Tone::Grey, ""),
            Some(Integrity::NotChecked) => (Tone::Grey, icon::UNKNOWN),
            Some(Integrity::Verified { .. }) => (Tone::Green, icon::OK),
            Some(Integrity::NoChecksum) => (Tone::Amber, icon::WARNING),
            Some(Integrity::Mismatch { .. }) => (Tone::Red, icon::FAIL),
        };
        let stroke = if tone == Tone::Red {
            Stroke::new(1.5, tone.ink(dark))
        } else {
            border
        };
        eframe::egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(stroke)
            .corner_radius(3.0)
            .inner_margin(vec2(7.0, 3.0))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                ui.set_height(ROW - 8.0);
                ui.spacing_mut().interact_size.y = ROW - 8.0;
                ui.horizontal(|ui| {
                    let Some(view) = view else {
                        ui.weak(lang.t("gui.slots.empty"));
                        return;
                    };
                    ui.label(tinted(mark, tone.ink(dark)));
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
            let save = format!("{} {}", icon::SAVE, lang.t("gui.compatibility.save"));
            if ui.button(save).clicked() {
                self.files.ask(Purpose::Compatibility);
            }
        });
    }

    /// The way out for an official firmware that was not recognized. Every
    /// other reason to refuse a flash is final.
    fn unrecognized(&mut self, ui: &mut Ui, report: &Report) {
        let lang = self.lang;
        if !report.unrecognized {
            let refused = |c: &Check| c.id == CheckId::Model && c.outcome == Outcome::Fail;
            if report.checks.iter().any(refused) {
                ui.weak(lang.t("gui.unrecognized.not_offered"));
            }
            return;
        }
        let blocker = self.accept_blocker();
        let clicked = notice(ui, Tone::Red, icon::STOP_SIGN, |ui| {
            ui.label(lang.t("gui.unrecognized.offer"));
            ui.visuals_mut().override_text_color = None;
            let why = blocker
                .map(|code| format!("{code}: {}", code.text(lang).name))
                .unwrap_or_default();
            ui.add_enabled(
                blocker.is_none(),
                Button::new(lang.t("gui.unrecognized.button")),
            )
            .on_disabled_hover_text(why)
            .clicked()
        });
        if clicked {
            self.dialogs.push(Dialog::Unrecognized {
                ticks: [false; 3],
                typed: String::new(),
            });
        }
    }

    fn check_line(&mut self, ui: &mut Ui, check: &Check) {
        let lang = self.lang;
        let (tone, mark) = outcome_look(check.outcome);
        ui.horizontal_top(|ui| {
            ui.label(tinted(mark, tone.ink(is_dark(ui))));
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
        use eframe::egui::{Align2, Color32, FontId, Id, LayerId, Order};
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("drop")));
        let rect = ctx.content_rect();
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha(170));
        let text = if self.state().is_busy() {
            "gui.why.busy"
        } else {
            "gui.slots.drop_here"
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            self.lang.t(text),
            FontId::proportional(24.0),
            Color32::WHITE,
        );
    }
}

pub(crate) fn verdict_banner(ui: &mut Ui, lang: rustodin_core::Lang, report: &Report) {
    let (tone, mark) = verdict_look(report.verdict);
    notice(ui, tone, mark, |ui| {
        ui.label(bold(lang.t(report.verdict.key())).size(15.0));
        ui.label(lang.t(report.verdict.meaning_key()));
    });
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
