//! Dialogs. Only the newest one is shown, and none of them starts anything on
//! its own.

use std::sync::Arc;

use eframe::egui::{self, Context, Grid, Id, Modal, ScrollArea, Ui};
use rustodin_app::{Doubtful, FlashOptions, OperationReport};
use rustodin_core::{ConnectionMode, DeviceFact, FirmwareFact, Sanitizer, format};
use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode, Severity};
use rustodin_firmware::Fit;
use rustodin_storage::Operation;
use rustodin_validator::{Exception, Verdict};

use crate::gui::{Rustodin, result_word};
use crate::tasks::AdbTask;
use crate::theme::{Tone, bold, colors};
use crate::views::{fit_line, package_facts, step_look, verdict_banner};
use crate::widgets::{
    Look, button, button_if, card, cookie, field, footer, icon, mono, notice, row, tick, tinted,
    toned,
};
use crate::worker::Command;

#[derive(Debug, Clone)]
pub(crate) enum Dialog {
    Problem(Diagnosis),
    /// The last question before a flash.
    Confirm {
        understood: bool,
        typed: String,
        /// The user goes on in spite of the analysis.
        accept: bool,
    },
    /// The analysis refused the files, and the user may take the risk.
    TakeRisk {
        exception: Exception,
        /// One for each box that must be ticked.
        ticks: [bool; 3],
        typed: String,
    },
    /// Files that were not loaded, because their names are about another device.
    Doubtful(Arc<Doubtful>),
    /// The one question before a package goes to the recovery.
    Install {
        /// Only asked when the file seems to be for another device.
        checked: bool,
    },
    /// Shown before a custom recovery or vbmeta, until the user hides it. It
    /// always comes back when Android says that the bootloader is locked.
    CustomImage {
        hide: bool,
    },
    /// What will be downloaded, from where, and under which terms.
    DownloadAdb,
    /// Offers the menu entry of the AppImage.
    OfferMenu,
    Finished(OperationReport),
    /// The support report, for reading before it is shared.
    Report(String),
    AllowHardware {
        understood: bool,
        then: Afterwards,
    },
    ClearHistory,
    /// The window cannot close while the device is being written.
    CannotClose,
}

/// What the user was doing when the permission to write was missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Afterwards {
    Nothing,
    Start,
    Accept,
}

/// What is said to who goes on in spite of the analysis.
struct RiskWords {
    title: &'static str,
    risks: [&'static str; 4],
    ticks: [&'static str; 3],
    /// Name of the field for the model.
    model: &'static str,
    type_model: &'static str,
    go_on: &'static str,
    reminder: &'static str,
}

impl RiskWords {
    const fn of(exception: Exception, says_locked: bool) -> Self {
        match exception {
            Exception::UnrecognizedFirmware => Self {
                title: "gui.unrecognized.title",
                risks: [
                    "gui.unrecognized.brick",
                    "gui.unrecognized.signature",
                    "gui.unrecognized.network",
                    "gui.unrecognized.help",
                ],
                ticks: [
                    "gui.unrecognized.tick_model",
                    "gui.unrecognized.tick_backup",
                    "gui.unrecognized.tick_risk",
                ],
                model: "context.firmware_model",
                type_model: "gui.unrecognized.type_model",
                go_on: "gui.unrecognized.go_on",
                reminder: "gui.unrecognized.reminder",
            },
            Exception::CustomImage => Self {
                title: "gui.false_positive.title",
                risks: [
                    "gui.false_positive.doubt",
                    "gui.false_positive.brick",
                    if says_locked {
                        "gui.custom_image.locked"
                    } else {
                        "gui.custom_image.unlocked"
                    },
                    "gui.custom_image.knox",
                ],
                ticks: [
                    "gui.false_positive.tick_image",
                    "gui.false_positive.tick_backup",
                    "gui.unrecognized.tick_risk",
                ],
                model: "context.device_model",
                type_model: "gui.false_positive.type_model",
                go_on: "gui.false_positive.go_on",
                reminder: "gui.false_positive.reminder",
            },
        }
    }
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
            return self.curtain.draw(ctx, None);
        };
        let position = self.dialogs.len();
        // A failure that needs action must not vanish with a stray click.
        let sticky = match &dialog {
            Dialog::Problem(p) => p.code.severity() == Severity::Critical,
            Dialog::Finished(report) => !report.success,
            _ => false,
        };
        let height = ctx.content_rect().height();
        let frame = egui::Frame::window(&ctx.global_style()).inner_margin(24.0);
        let id = Id::unique("dialog");
        // The curtain has its own way to show it.
        let area = Modal::default_area(id).fade_in(false);
        let modal = Modal::new(id).area(area).frame(frame);
        let response = modal.show(ctx, |ui| {
            ui.set_width(ctx.content_rect().width().min(620.0) - 90.0);
            ui.set_max_height(height - 110.0);
            match &mut dialog {
                Dialog::Problem(diagnosis) => self.problem_dialog(ui, diagnosis),
                Dialog::Confirm {
                    understood,
                    typed,
                    accept,
                } => self.confirm_dialog(ui, understood, typed, *accept),
                Dialog::TakeRisk {
                    exception,
                    ticks,
                    typed,
                } => self.risk_dialog(ui, *exception, ticks, typed),
                Dialog::Doubtful(doubtful) => self.doubtful_dialog(ui, doubtful),
                Dialog::Install { checked } => self.install_dialog(ui, checked),
                Dialog::CustomImage { hide } => self.custom_image_dialog(ui, hide),
                Dialog::DownloadAdb => self.download_adb_dialog(ui),
                Dialog::OfferMenu => self.offer_menu_dialog(ui),
                Dialog::Finished(report) => self.finished_dialog(ui, report),
                Dialog::Report(text) => self.report_dialog(ui, text),
                Dialog::AllowHardware { understood, then } => {
                    self.hardware_dialog(ui, understood, *then)
                }
                Dialog::ClearHistory => self.clear_history_dialog(ui),
                Dialog::CannotClose => self.cannot_close_dialog(ui),
            }
        });
        let kind = std::mem::discriminant(&dialog);
        self.curtain
            .draw(ctx, Some((kind, response.response.layer_id)));
        let dismissed = !sticky && response.should_close();
        if response.inner == Answer::Stay && !dismissed {
            // Below anything that was opened meanwhile.
            self.dialogs
                .insert(position.min(self.dialogs.len()), dialog);
        } else if dismissed && matches!(dialog, Dialog::Doubtful(_)) {
            self.send(Command::AnswerDoubtful(false));
        }
    }

    fn title(ui: &mut Ui, tone: Tone, mark: &str, text: &str) {
        let (back, front) = tone.solid(colors(ui));
        ui.horizontal(|ui| {
            cookie(ui, 46.0, mark, back, front);
            ui.add_space(4.0);
            ui.add(egui::Label::new(bold(text).size(20.0)).wrap());
        });
        ui.add_space(6.0);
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
                DeviceCondition::NotContacted
                | DeviceCondition::OnlyRead
                | DeviceCondition::OnlyRestarted => (Tone::Blue, icon::INFO),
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
            let close = button(ui, Look::Filled, "", lang.t("gui.close")).clicked();
            let guide = button(ui, Look::Tonal, icon::BOOK, lang.t("gui.open_guide")).clicked();
            if button(ui, Look::Text, icon::COPY, lang.t("gui.problem.copy")).clicked() {
                ui.ctx()
                    .copy_text(diagnosis.render(lang, &Sanitizer::new()));
            }
            if guide {
                self.open_guide(diagnosis.code.guide());
            }
            let download = diagnosis.code == ErrorCode::AdbMissing
                && self.adb_downloadable()
                && button(ui, Look::Tonal, icon::DOWNLOAD, lang.t("gui.adb.download")).clicked();
            if download {
                self.offer_adb();
            }
            if close || guide || download {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn confirm_dialog(
        &mut self,
        ui: &mut Ui,
        understood: &mut bool,
        typed: &mut String,
        accept: bool,
    ) -> Answer {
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
        // A device in Download Mode may not say its model.
        let word = model
            .clone()
            .unwrap_or_else(|| lang.t("gui.confirm.word").to_owned());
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
                        lang.bytes(snapshot.firmware.total_len()),
                    );
                });
            ui.add_space(4.0);
            if let Some(report) = &snapshot.report {
                verdict_banner(ui, lang, report);
            }
            if let Some(exception) = self.exception().filter(|_| accept) {
                let locked = snapshot.says_locked();
                let reminder = RiskWords::of(exception, locked).reminder;
                toned(ui, Tone::Red, icon::STOP_SIGN, lang.t(reminder));
            }
            if !snapshot.rehearsed && self.settings.simulator {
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
                tick(ui, understood, lang.t("gui.confirm.understood"));
                let ask = if model.is_some() {
                    "gui.confirm.type_model"
                } else {
                    "gui.confirm.type_word"
                };
                ui.label(lang.tf(ask, &[("model", &word)]));
                // Without the word itself as a hint, which looks like it was typed.
                let hint = lang.t("gui.confirm.hint");
                ui.add(field(typed).hint_text(hint).desired_width(180.0))
                    .accessible_name(lang.t("gui.confirm.title"));
            }
        });
        let named = typed.trim().eq_ignore_ascii_case(&word);
        let verdict = snapshot
            .report
            .as_ref()
            .map_or(Verdict::NotVerified, |r| r.verdict);
        let blocker = if accept {
            self.accept_blocker()
        } else {
            self.start_blocker()
        };
        let ready = blocker.is_none()
            && (simulated || (*understood && named && (accept || verdict.allows_flash())));
        footer(ui, |ui| {
            let tone = if simulated { Tone::Violet } else { Tone::Red };
            let text = lang.t(if simulated {
                "gui.confirm.go_simulated"
            } else {
                "gui.confirm.go"
            });
            let go = button_if(ui, ready, Look::Solid(tone), icon::START, text)
                .on_disabled_hover_text(lang.t("gui.confirm.missing"))
                .clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            if go {
                self.send(Command::Flash(FlashOptions {
                    auto_reboot: self.settings.auto_reboot,
                    confirmed: !simulated,
                    accept_risk: accept,
                }));
            }
            if go || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    /// The user wants to go on in spite of the analysis. The device itself still
    /// decides whether to accept the files.
    fn risk_dialog(
        &mut self,
        ui: &mut Ui,
        exception: Exception,
        ticks: &mut [bool; 3],
        typed: &mut String,
    ) -> Answer {
        let lang = self.lang;
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let words = RiskWords::of(exception, snapshot.says_locked());
        Self::title(ui, Tone::Red, icon::STOP_SIGN, lang.t(words.title));
        let unknown = lang.t("gui.unavailable");
        let firmware = snapshot
            .firmware_fact(FirmwareFact::Model)
            .map_or(unknown, |model| model.value.as_str());
        let device = snapshot.device.as_ref().and_then(|d| d.model());
        let device = device.as_ref().map(|model| model.as_str());
        // A firmware is taken for its own model, and an image for the device.
        let word = match exception {
            Exception::UnrecognizedFirmware => firmware,
            Exception::CustomImage => device.unwrap_or(firmware),
        };
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            Grid::new("risk")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let device = device.unwrap_or(unknown);
                    row(ui, lang.t("context.device_model"), bold(device));
                    if exception == Exception::UnrecognizedFirmware {
                        row(ui, lang.t("context.firmware_model"), bold(firmware));
                        return;
                    }
                    for (_, package) in snapshot.firmware.packages() {
                        row(ui, lang.t("context.file"), package.file_name());
                    }
                });
            ui.add_space(4.0);
            notice(ui, Tone::Red, icon::WARNING, |ui| {
                for key in words.risks {
                    ui.label(format!("• {}", lang.t(key)));
                }
            });
            ui.add_space(4.0);
            for (on, key) in ticks.iter_mut().zip(words.ticks) {
                tick(ui, on, lang.t(key));
            }
            ui.label(lang.tf(words.type_model, &[("model", word)]));
            ui.add(field(typed).hint_text(word).desired_width(180.0))
                .accessible_name(lang.t(words.model));
        });
        let ready = self.accept_blocker().is_none()
            && self.exception() == Some(exception)
            && ticks.iter().all(|on| *on)
            && typed.trim().eq_ignore_ascii_case(word);
        footer(ui, |ui| {
            let go = button_if(ui, ready, Look::Solid(Tone::Red), "", lang.t(words.go_on))
                .on_disabled_hover_text(lang.t("gui.confirm.missing"))
                .clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            if go {
                // The usual summary still comes, with its own confirmation. The
                // model of the device does not have to be typed twice.
                let typed = match exception {
                    Exception::UnrecognizedFirmware => String::new(),
                    Exception::CustomImage => std::mem::take(typed),
                };
                self.confirm(true, typed);
            }
            if go || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    /// The files say nothing inside, so only the user can tell.
    fn doubtful_dialog(&mut self, ui: &mut Ui, doubtful: &Doubtful) -> Answer {
        let lang = self.lang;
        Self::title(ui, Tone::Amber, icon::WARNING, lang.t("gui.doubtful.title"));
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            Grid::new("doubtful")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    for file in &doubtful.files {
                        row(ui, lang.t("context.file"), bold(&file.name));
                        row(ui, lang.t("gui.doubtful.about"), bold(&file.made_for));
                    }
                    if let Some(target) = self.snapshot.target() {
                        row(ui, lang.t("gui.doubtful.device"), bold(target.text()));
                    }
                });
            ui.add_space(4.0);
            notice(ui, Tone::Amber, icon::WARNING, |ui| {
                ui.label(lang.t("gui.doubtful.why"))
            });
        });
        footer(ui, |ui| {
            let leave = button(ui, Look::Filled, "", lang.t("gui.doubtful.leave")).clicked();
            let load = button(ui, Look::Text, "", lang.t("gui.doubtful.load")).clicked();
            if load || leave {
                self.send(Command::AnswerDoubtful(load));
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    /// Choosing the file and saying yes here is all that the user has to do.
    fn install_dialog(&mut self, ui: &mut Ui, checked: &mut bool) -> Answer {
        let lang = self.lang;
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let (Some(package), Some(fit)) = (snapshot.sideload.as_deref(), snapshot.sideload_fit())
        else {
            return Answer::Close;
        };
        let device = snapshot.device.as_deref();
        let mode = device.map(|d| d.mode).unwrap_or_default();
        Self::title(ui, Tone::Blue, icon::SEND, lang.t("gui.sideload.confirm"));
        let doubtful = matches!(fit, Fit::Doubtful | Fit::OtherVariant);
        let room = (ui.available_height() - 60.0).max(140.0);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            Grid::new("install")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let known: Vec<String> = [
                        device.and_then(|d| d.text(DeviceFact::MarketingName)),
                        device.and_then(|d| d.text(DeviceFact::Model)),
                        device.and_then(|d| d.text(DeviceFact::Codename)),
                    ]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned)
                    .collect();
                    let name = if known.is_empty() {
                        lang.t("gui.strip.unknown_model").to_owned()
                    } else {
                        known.join(" · ")
                    };
                    row(ui, lang.t("gui.compare.device"), bold(name));
                    row(ui, lang.t("gui.contents.image"), bold(package.file_name()));
                });
            package_facts(ui, lang, package, snapshot.target().as_ref());
            fit_line(ui, lang, package, snapshot.target().as_ref(), fit);
            ui.add_space(6.0);
            let next = if mode == ConnectionMode::Sideload {
                "gui.sideload.confirm_now"
            } else {
                "gui.sideload.confirm_restart"
            };
            notice(ui, Tone::Blue, icon::INFO, |ui| {
                ui.label(lang.t(next));
                ui.label(lang.t("gui.sideload.confirm_risk"));
            });
            if doubtful {
                ui.add_space(4.0);
                tick(ui, checked, lang.t("gui.sideload.confirm_other"));
            }
        });
        let blocker = snapshot.sideload_blocker();
        let ready = blocker.is_none() && (*checked || !doubtful);
        footer(ui, |ui| {
            let why = blocker.map_or("gui.confirm.missing", |b| b.key());
            let text = lang.t("gui.sideload.install");
            let go = button_if(ui, ready, Look::Filled, icon::SEND, text)
                .on_disabled_hover_text(lang.t(why))
                .clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            if go {
                self.send(Command::Sideload);
            }
            if go || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn custom_image_dialog(&mut self, ui: &mut Ui, hide: &mut bool) -> Answer {
        let lang = self.lang;
        Self::title(
            ui,
            Tone::Amber,
            icon::WARNING,
            lang.t("gui.custom_image.title"),
        );
        let locked = self.snapshot.says_locked();
        if locked {
            notice(ui, Tone::Amber, icon::WARNING, |ui| {
                ui.label(lang.t("gui.custom_image.locked"));
            });
            ui.add_space(4.0);
        }
        for key in [
            "gui.custom_image.unlocked",
            "gui.custom_image.knox",
            "gui.custom_image.source",
        ] {
            ui.label(format!("• {}", lang.t(key)));
            ui.add_space(3.0);
        }
        if !locked {
            tick(ui, hide, lang.t("gui.custom_image.hide"));
        }
        footer(ui, |ui| {
            let go = button(
                ui,
                Look::Solid(Tone::Amber),
                "",
                lang.t("gui.custom_image.go_on"),
            )
            .clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            let guide = button(ui, Look::Text, icon::BOOK, lang.t("gui.open_guide")).clicked();
            if go {
                if *hide {
                    let ctx = ui.ctx().clone();
                    self.change_settings(&ctx, |s| s.hide_image_warning = true);
                }
                self.confirm(false, String::new());
            }
            if guide {
                self.open_guide("unlock-requirements");
            }
            if go || cancel || guide {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    pub(crate) fn adb_downloadable(&self) -> bool {
        rustodin_adb::release().is_some()
            && self.adb_program.is_none()
            && self.adb_download.is_none()
    }

    fn download_adb_dialog(&mut self, ui: &mut Ui) -> Answer {
        let lang = self.lang;
        let Some(release) = rustodin_adb::release() else {
            return Answer::Close;
        };
        Self::title(ui, Tone::Blue, icon::DOWN, lang.t("gui.adb.title"));
        ui.label(lang.t("gui.adb.about"));
        ui.add_space(4.0);
        let folder = self.worker.paths.platform_tools();
        Grid::new("adb")
            .num_columns(2)
            .spacing([12.0, 3.0])
            .show(ui, |ui| {
                row(ui, lang.t("gui.adb.version"), release.version);
                row(ui, lang.t("gui.adb.size"), lang.bytes(release.size));
                row(ui, lang.t("gui.adb.source"), mono(release.url));
                row(
                    ui,
                    lang.t("gui.adb.folder"),
                    mono(folder.display().to_string()),
                );
            });
        ui.add_space(4.0);
        ui.label(lang.t("gui.adb.terms"));
        ui.hyperlink(rustodin_adb::TERMS);
        ui.add_space(3.0);
        ui.weak(lang.t("gui.adb.private"));
        footer(ui, |ui| {
            let go = button(ui, Look::Filled, icon::DOWNLOAD, lang.t("gui.adb.accept")).clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            if go {
                self.adb_download = Some(AdbTask::start(ui.ctx(), release, folder));
                self.page = crate::gui::Page::Device;
            }
            if go || cancel {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn offer_menu_dialog(&mut self, ui: &mut Ui) -> Answer {
        let lang = self.lang;
        Self::title(ui, Tone::Blue, icon::INFO, lang.t("gui.menu.title"));
        ui.label(lang.t("gui.menu.about"));
        ui.weak(lang.t("gui.menu.undo"));
        footer(ui, |ui| {
            let add = button(ui, Look::Filled, "", lang.t("gui.menu.add")).clicked();
            let not_now = button(ui, Look::Text, "", lang.t("gui.menu.not_now")).clicked();
            if add {
                self.change_menu(true);
            }
            if add || not_now {
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| s.menu_offered = true);
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }

    fn finished_dialog(&mut self, ui: &mut Ui, report: &OperationReport) -> Answer {
        let lang = self.lang;
        let word = result_word(report);
        let (tone, mark) = match (report.success, report.confirmed) {
            (true, true) => (Tone::Green, icon::OK),
            (true, false) => (Tone::Amber, icon::PHONE),
            (false, _) => (Tone::Red, icon::FAIL),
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
                Operation::Sideload if !report.success => ui.label(""),
                Operation::Sideload if report.confirmed => {
                    ui.label(lang.t("gui.finished.sideload"))
                }
                Operation::Sideload => ui.label(lang.t("gui.finished.sideload_sent")),
            };
            Grid::new("finished")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    row(ui, lang.t("gui.strip.time"), format::clock(report.elapsed));
                    row(ui, lang.t("gui.operation.amount"), lang.bytes(report.bytes));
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
                    ui.label(tinted(mark, tone.ink(colors(ui))));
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
            let close = button(ui, Look::Filled, "", lang.t("gui.close")).clicked();
            let mut details = false;
            if let Some(folder) = &report.logs {
                let text = lang.t("gui.sideload.open_logs");
                if button(ui, Look::Tonal, icon::FOLDER, text).clicked() {
                    self.open_folder(folder);
                }
            }
            if let Some(problem) = &report.problem {
                details = button(ui, Look::Tonal, "", lang.t("gui.finished.problem")).clicked();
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
        let fill = colors(ui).field();
        card(ui, fill, |ui| {
            ScrollArea::both()
                .max_height(room)
                .show(ui, |ui| ui.label(mono(text)));
        });
        footer(ui, |ui| {
            let close = button(ui, Look::Filled, "", lang.t("gui.close")).clicked();
            if button(ui, Look::Tonal, icon::COPY, lang.t("gui.copy")).clicked() {
                ui.ctx().copy_text(text.to_owned());
            }
            if close { Answer::Close } else { Answer::Stay }
        })
    }

    fn hardware_dialog(&mut self, ui: &mut Ui, understood: &mut bool, then: Afterwards) -> Answer {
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
        tick(ui, understood, lang.t("gui.hardware.understood"));
        footer(ui, |ui| {
            let text = lang.t("gui.hardware.allow");
            let allow = button_if(ui, *understood, Look::Solid(Tone::Red), "", text).clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
            if allow {
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| s.hardware_flash = true);
                // The flash still has its own confirmation.
                match then {
                    Afterwards::Nothing => {}
                    Afterwards::Start => self.ask_to_start(),
                    Afterwards::Accept => self.ask_to_accept(),
                }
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
            let clear = button(
                ui,
                Look::Solid(Tone::Red),
                icon::TRASH,
                lang.t("gui.history.clear"),
            )
            .clicked();
            let cancel = button(ui, Look::Text, "", lang.t("gui.cancel")).clicked();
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
            if button(ui, Look::Filled, "", lang.t("gui.close")).clicked() {
                Answer::Close
            } else {
                Answer::Stay
            }
        })
    }
}
