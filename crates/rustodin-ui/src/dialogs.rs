//! Dialogs. Only the newest one is shown, and none of them starts anything on
//! its own.

use eframe::egui::{self, Button, Context, Grid, Id, Modal, ScrollArea, TextEdit, Ui};
use rustodin_app::{FlashOptions, OperationReport};
use rustodin_core::{Sanitizer, format};
use rustodin_diagnostics::{DeviceCondition, Diagnosis, Severity};
use rustodin_storage::Operation;
use rustodin_validator::Verdict;

use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::views::{step_look, verdict_banner};
use crate::widgets::{footer, group, icon, is_dark, mono, notice, row, tinted, toned};
use crate::worker::Command;

#[derive(Debug, Clone)]
pub(crate) enum Dialog {
    Problem(Diagnosis),
    /// The last question before a flash.
    Confirm {
        understood: bool,
        typed: String,
    },
    Finished(OperationReport),
    /// The support report, for reading before it is shared.
    Report(String),
    AllowHardware {
        understood: bool,
    },
    ClearHistory,
    /// The window cannot close while the device is being written.
    CannotClose,
}

/// What a dialog wants to happen after it is drawn.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Stay,
    Close,
}

impl Rustodin {
    pub(crate) fn show_dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialogs.pop() else {
            return;
        };
        let position = self.dialogs.len();
        // A failure that needs action must not vanish with a stray click.
        let sticky = match &dialog {
            Dialog::Problem(p) => p.code.severity() == Severity::Critical,
            Dialog::Finished(report) => !report.success,
            _ => false,
        };
        let height = ctx.content_rect().height();
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(16.0);
        let modal = Modal::new(Id::unique("dialog")).frame(frame);
        let response = modal.show(ctx, |ui| {
            ui.set_width(ctx.content_rect().width().min(580.0) - 60.0);
            ui.set_max_height(height - 90.0);
            match &mut dialog {
                Dialog::Problem(diagnosis) => self.problem_dialog(ui, diagnosis),
                Dialog::Confirm { understood, typed } => self.confirm_dialog(ui, understood, typed),
                Dialog::Finished(report) => self.finished_dialog(ui, report),
                Dialog::Report(text) => self.report_dialog(ui, text),
                Dialog::AllowHardware { understood } => self.hardware_dialog(ui, understood),
                Dialog::ClearHistory => self.clear_history_dialog(ui),
                Dialog::CannotClose => self.cannot_close_dialog(ui),
            }
        });
        let dismissed = !sticky && response.should_close();
        if response.inner == Answer::Stay && !dismissed {
            // Below anything that was opened meanwhile.
            self.dialogs
                .insert(position.min(self.dialogs.len()), dialog);
        }
    }

    fn title(ui: &mut Ui, tone: Tone, mark: &str, text: &str) {
        let ink = tone.ink(is_dark(ui));
        ui.horizontal_wrapped(|ui| {
            ui.label(tinted(mark, ink).size(20.0));
            ui.heading(text);
        });
        ui.separator();
    }

    fn problem_dialog(&mut self, ui: &mut Ui, diagnosis: &Diagnosis) -> Answer {
        let lang = self.lang;
        let text = diagnosis.code.text(lang);
        let severity = diagnosis.code.severity();
        let (tone, mark) = match severity {
            Severity::Warning => (Tone::Amber, icon::WARNING),
            Severity::Error => (Tone::Red, icon::FAIL),
            Severity::Critical => (Tone::Red, icon::STOP_SIGN),
        };
        Self::title(
            ui,
            tone,
            mark,
            &format!("{}: {}", lang.t(severity.key()), diagnosis.code),
        );
        ui.label(bold(&text.name).size(15.0));
        ui.add_space(4.0);
        // The buttons stay visible however long the text is.
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            if !diagnosis.context.is_empty() {
                Grid::new("context")
                    .num_columns(2)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (label, value) in &diagnosis.context {
                            row(ui, lang.t(label), bold(value));
                        }
                    });
                ui.add_space(4.0);
            }
            ui.label(bold(lang.t("gui.problem.what")));
            ui.label(&text.what);
            ui.add_space(4.0);
            ui.label(bold(lang.t("gui.problem.fix")));
            for (index, fix) in text.fixes.iter().enumerate() {
                ui.label(format!("{}. {fix}", index + 1));
            }
            ui.add_space(4.0);
            ui.label(bold(lang.t("gui.problem.state")));
            let state = match diagnosis.condition {
                DeviceCondition::NotContacted | DeviceCondition::OnlyRead => {
                    (Tone::Blue, icon::INFO)
                }
                DeviceCondition::WriteStarted { .. } | DeviceCondition::Unknown => {
                    (Tone::Red, icon::WARNING)
                }
            };
            notice(ui, state.0, state.1, |ui| {
                ui.label(diagnosis.condition.describe(lang))
            });
            ui.add_space(4.0);
            ui.collapsing(lang.t("gui.details"), |ui| {
                ui.label(bold(lang.t("diagnosis.causes")));
                for cause in &text.causes {
                    ui.label(format!("• {cause}"));
                }
                ui.add_space(3.0);
                Grid::new("problem")
                    .num_columns(2)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        row(ui, lang.t("diagnosis.stage"), lang.t(diagnosis.stage.key()));
                        row(
                            ui,
                            lang.t("diagnosis.retry"),
                            lang.t(diagnosis.code.retry().key()),
                        );
                        row(
                            ui,
                            lang.t("diagnosis.time"),
                            diagnosis.at.format("%Y-%m-%d %H:%M:%S").to_string(),
                        );
                        // The original text may contain a serial number or a user name.
                        row(
                            ui,
                            lang.t("diagnosis.original"),
                            mono(Sanitizer::new().clean(&diagnosis.original)),
                        );
                    });
            });
        });
        footer(ui, |ui| {
            let close = ui.button(lang.t("gui.close")).clicked();
            let guide = ui
                .button(format!("{} {}", icon::BOOK, lang.t("gui.open_guide")))
                .clicked();
            if ui
                .button(format!("{} {}", icon::COPY, lang.t("gui.problem.copy")))
                .clicked()
            {
                ui.ctx()
                    .copy_text(diagnosis.render(lang, &Sanitizer::new()));
            }
            if guide {
                self.open_guide(diagnosis.code.guide());
            }
            if close || guide {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn confirm_dialog(&mut self, ui: &mut Ui, understood: &mut bool, typed: &mut String) -> Answer {
        let lang = self.lang;
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let simulated = snapshot.simulator.is_some();
        let title = if simulated {
            "gui.confirm.title_simulated"
        } else {
            "gui.confirm.title"
        };
        Self::title(
            ui,
            if simulated { Tone::Violet } else { Tone::Red },
            icon::DOWN,
            lang.t(title),
        );
        let model = snapshot
            .device
            .as_ref()
            .and_then(|d| d.model())
            .map(|m| m.to_string());
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            Grid::new("confirm")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let unknown = lang.t("gui.unavailable");
                    row(
                        ui,
                        lang.t("gui.strip.device"),
                        bold(model.as_deref().unwrap_or(unknown)),
                    );
                    for (slot, package) in snapshot.firmware.packages() {
                        row(ui, slot.label(), package.file_name());
                    }
                    row(
                        ui,
                        lang.t("gui.confirm.amount"),
                        format::bytes(snapshot.firmware.total_len()),
                    );
                });
            ui.add_space(4.0);
            if let Some(report) = &snapshot.report {
                verdict_banner(ui, lang, report);
            }
            if !snapshot.rehearsed {
                toned(
                    ui,
                    Tone::Amber,
                    icon::WARNING,
                    lang.t("gui.confirm.not_rehearsed"),
                );
            }
            if snapshot.firmware.erases_data() {
                toned(
                    ui,
                    Tone::Amber,
                    icon::WARNING,
                    lang.t("gui.firmware.erases"),
                );
            }
            if simulated {
                toned(
                    ui,
                    Tone::Violet,
                    icon::SIMULATE,
                    lang.t("gui.confirm.simulated"),
                );
            } else {
                ui.add_space(4.0);
                notice(ui, Tone::Red, icon::STOP_SIGN, |ui| {
                    ui.label(lang.t("gui.confirm.hardware"))
                });
                ui.add_space(4.0);
                ui.checkbox(understood, lang.t("gui.confirm.understood"));
                if let Some(model) = &model {
                    ui.label(lang.tf("gui.confirm.type_model", &[("model", model)]));
                    ui.add(
                        TextEdit::singleline(typed)
                            .hint_text(model.clone())
                            .desired_width(160.0),
                    )
                    .accessible_name(lang.t("gui.confirm.title"));
                }
            }
        });
        // Without a model there is nothing to type, and nothing to allow.
        let named = model
            .as_ref()
            .is_some_and(|m| typed.trim().eq_ignore_ascii_case(m));
        let verdict = snapshot
            .report
            .as_ref()
            .map_or(Verdict::NotVerified, |r| r.verdict);
        let ready = self.start_blocker().is_none()
            && (simulated || (*understood && named && verdict.allows_flash()));
        footer(ui, |ui| {
            let tone = if simulated { Tone::Violet } else { Tone::Red };
            let dark = is_dark(ui);
            let text = lang.t(if simulated {
                "gui.confirm.go_simulated"
            } else {
                "gui.confirm.go"
            });
            let go = Button::new(bold(format!("{} {text}", icon::START)).color(tone.ink(dark)))
                .fill(tone.fill(dark));
            let go = ui
                .add_enabled(ready, go)
                .on_disabled_hover_text(lang.t("gui.confirm.missing"))
                .clicked();
            let cancel = ui.button(lang.t("gui.cancel")).clicked();
            if go {
                self.last_report = None;
                self.progress = None;
                self.send(Command::Flash(FlashOptions {
                    auto_reboot: self.settings.auto_reboot,
                    confirmed: !simulated,
                }));
            }
            if go || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn finished_dialog(&mut self, ui: &mut Ui, report: &OperationReport) -> Answer {
        let lang = self.lang;
        let (tone, mark, word) = if report.success {
            (Tone::Green, icon::OK, "PASS")
        } else {
            (Tone::Red, icon::FAIL, "FAIL")
        };
        Self::title(
            ui,
            tone,
            mark,
            &format!("{word} · {}", lang.t(report.operation.key())),
        );
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            match report.operation {
                Operation::DryRun => ui.label(lang.t("gui.finished.dry_run")),
                Operation::SimulatedFlash => ui.label(lang.t("gui.finished.simulated")),
                Operation::Flash if report.success => ui.label(lang.t("gui.finished.flash")),
                Operation::Flash => ui.label(""),
            };
            Grid::new("finished")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    row(ui, lang.t("gui.strip.time"), format::clock(report.elapsed));
                    row(
                        ui,
                        lang.t("gui.operation.amount"),
                        format::bytes(report.bytes),
                    );
                    if !report.partitions.is_empty() {
                        let count = report.partitions.len().to_string();
                        let key = if report.operation == Operation::DryRun {
                            "gui.finished.partitions_checked"
                        } else {
                            "gui.finished.partitions"
                        };
                        row(
                            ui,
                            lang.t(key),
                            format!("{count}: {}", report.partitions.join(", ")),
                        );
                    }
                });
            ui.add_space(4.0);
            for step in &report.steps {
                let (tone, mark) = step_look(step.outcome);
                ui.horizontal_top(|ui| {
                    ui.label(tinted(mark, tone.ink(is_dark(ui))));
                    ui.vertical(|ui| ui.label(step.text(lang)));
                });
            }
            if let Some(problem) = &report.problem {
                let text = problem.code.text(lang);
                ui.add_space(4.0);
                notice(ui, Tone::Red, icon::FAIL, |ui| {
                    ui.label(bold(format!("{}: {}", problem.code, text.name)));
                    ui.label(&text.what);
                    ui.label(problem.condition.describe(lang));
                });
            }
        });
        footer(ui, |ui| {
            let close = ui.button(lang.t("gui.close")).clicked();
            let mut details = false;
            if let Some(problem) = &report.problem {
                details = ui.button(lang.t("gui.finished.problem")).clicked();
                if details {
                    self.dialogs.push(Dialog::Problem(problem.clone()));
                }
            }
            if close || details {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn report_dialog(&mut self, ui: &mut Ui, text: &str) -> Answer {
        let lang = self.lang;
        Self::title(ui, Tone::Blue, icon::SAVE, lang.t("gui.report.title"));
        ui.label(lang.t("gui.report.about"));
        let room = (ui.available_height() - 60.0).max(140.0);
        group(ui, "", |ui| {
            ScrollArea::both()
                .max_height(room)
                .show(ui, |ui| ui.label(mono(text)));
        });
        footer(ui, |ui| {
            let close = ui.button(lang.t("gui.close")).clicked();
            if ui
                .button(format!("{} {}", icon::COPY, lang.t("gui.copy")))
                .clicked()
            {
                ui.ctx().copy_text(text.to_owned());
            }
            if close { Answer::Close } else { Answer::Stay }
        })
    }

    fn hardware_dialog(&mut self, ui: &mut Ui, understood: &mut bool) -> Answer {
        let lang = self.lang;
        Self::title(ui, Tone::Red, icon::WARNING, lang.t("gui.hardware.title"));
        for key in [
            "gui.hardware.untested",
            "gui.hardware.risk",
            "gui.hardware.advice",
        ] {
            ui.label(lang.t(key));
            ui.add_space(3.0);
        }
        ui.checkbox(understood, lang.t("gui.hardware.understood"));
        footer(ui, |ui| {
            let allow = Button::new(lang.t("gui.hardware.allow"));
            let allow = ui.add_enabled(*understood, allow).clicked();
            let cancel = ui.button(lang.t("gui.cancel")).clicked();
            if allow {
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| s.hardware_flash = true);
            }
            if allow || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn clear_history_dialog(&mut self, ui: &mut Ui) -> Answer {
        let lang = self.lang;
        Self::title(ui, Tone::Amber, icon::TRASH, lang.t("gui.history.clear"));
        ui.label(lang.t("gui.history.clear_question"));
        footer(ui, |ui| {
            let clear = ui.button(lang.t("gui.history.clear")).clicked();
            let cancel = ui.button(lang.t("gui.cancel")).clicked();
            if clear {
                self.send(Command::ClearHistory);
            }
            if clear || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn cannot_close_dialog(&mut self, ui: &mut Ui) -> Answer {
        let lang = self.lang;
        Self::title(
            ui,
            Tone::Red,
            icon::STOP_SIGN,
            lang.t("gui.cannot_close.title"),
        );
        ui.label(lang.t("gui.cannot_close.text"));
        footer(ui, |ui: &mut egui::Ui| {
            if ui.button(lang.t("gui.close")).clicked() {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }
}
