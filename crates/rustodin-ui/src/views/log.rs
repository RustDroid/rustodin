//! The log, always on the left as in the original program.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, ComboBox, FontId, Label, ScrollArea, Sense, TextEdit, Ui};
use rustodin_diagnostics::{Diagnosis, ErrorCode, Stage};
use rustodin_logging::{Filter, Level, LogRecord, LogView, export_json, export_text};

use crate::dialogs::Dialog;
use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::Tone;
use crate::widgets::{empty, icon, icon_button, is_dark, mono};

#[derive(Debug)]
pub(crate) struct LogPanel {
    filter: Filter,
    follow: bool,
    /// An earlier session being read instead of the current one.
    past: Option<(String, LogView)>,
    shown: Vec<Arc<LogRecord>>,
    /// What `shown` was computed from.
    basis: Option<((u64, usize), Filter)>,
    /// Devices named in `shown`.
    devices: Vec<String>,
    /// Earlier sessions, read from the disk when the menu opens.
    sessions: Option<(Instant, Vec<PathBuf>)>,
    selected: Option<Arc<LogRecord>>,
    wants_focus: bool,
}

impl Default for LogPanel {
    fn default() -> Self {
        Self {
            filter: Filter::default(),
            follow: true,
            past: None,
            shown: Vec::new(),
            basis: None,
            devices: Vec::new(),
            sessions: None,
            selected: None,
            wants_focus: false,
        }
    }
}

impl LogPanel {
    pub(crate) fn focus_search(&mut self) {
        self.wants_focus = true;
    }
}

const fn tone(level: Level) -> Option<Tone> {
    match level {
        Level::Trace | Level::Debug => Some(Tone::Grey),
        Level::Info => None,
        Level::Success => Some(Tone::Green),
        Level::Warning => Some(Tone::Amber),
        Level::Error | Level::Critical => Some(Tone::Red),
    }
}

impl Rustodin {
    pub(crate) fn log_tab(&mut self, ui: &mut Ui) {
        self.log.filter.technical = self.settings.technical_log;
        self.log_toolbar(ui);
        self.refresh_log();
        let details = self.log.selected.as_ref().map_or(0.0, |_| 118.0);
        let height = (ui.available_height() - details).max(60.0);
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .inner_margin(4.0)
            .show(ui, |ui| {
                ui.set_height(height - 10.0);
                ui.set_width(ui.available_width());
                self.log_lines(ui);
            });
        self.log_details(ui);
    }

    /// Filters again only when something changed, so that a long log costs
    /// nothing while a flash is running.
    fn refresh_log(&mut self) {
        let lang = self.lang;
        let panel = &mut self.log;
        let version = match &panel.past {
            Some((_, view)) => (u64::MAX, view.records.len()),
            None => self.worker.log.version(),
        };
        let basis = (version, panel.filter.clone());
        if panel.basis.as_ref() == Some(&basis) {
            return;
        }
        let records = match &panel.past {
            Some((_, view)) => view.records.clone(),
            None => self.worker.log.view().records,
        };
        panel.shown = records
            .into_iter()
            .filter(|r| panel.filter.accepts(r, lang))
            .collect();
        let mut devices: Vec<&String> = panel
            .shown
            .iter()
            .filter_map(|r| r.device.as_ref())
            .chain(&panel.filter.device)
            .collect();
        devices.sort_unstable();
        devices.dedup();
        panel.devices = devices.into_iter().cloned().collect();
        panel.basis = Some(basis);
    }

    fn log_toolbar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal_wrapped(|ui| {
            let hint = format!("{} {}", icon::SEARCH, lang.t("gui.log.search"));
            let field = TextEdit::singleline(&mut self.log.filter.search)
                .hint_text(hint)
                .desired_width(130.0);
            let search = ui.add(field).accessible_name(lang.t("gui.log.search"));
            if std::mem::take(&mut self.log.wants_focus) {
                search.request_focus();
            }

            ui.menu_button(lang.t("gui.log.levels"), |ui| {
                for level in Level::ALL {
                    if level.is_technical() && !self.settings.technical_log {
                        continue;
                    }
                    let mut on = self.log.filter.levels.contains(&level);
                    if ui.checkbox(&mut on, level.label()).changed() {
                        if on {
                            self.log.filter.levels.push(level);
                        } else {
                            self.log.filter.levels.retain(|l| *l != level);
                        }
                    }
                }
            });
            self.log_device_filter(ui);

            let mut technical = self.settings.technical_log;
            if ui
                .toggle_value(&mut technical, lang.t("gui.log.technical"))
                .on_hover_text(lang.t("gui.log.technical_hint"))
                .changed()
            {
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| s.technical_log = technical);
            }
            ui.toggle_value(&mut self.log.follow, lang.t("gui.log.follow"))
                .on_hover_text(lang.t("gui.log.follow_hint"));
            self.log_menu(ui);
        });
        if let Some((name, _)) = &self.log.past {
            let text = lang.tf("gui.log.past", &[("name", name)]);
            let back = ui
                .horizontal_wrapped(|ui| {
                    ui.label(text);
                    ui.button(lang.t("gui.log.back")).clicked()
                })
                .inner;
            if back {
                self.log.past = None;
                self.log.selected = None;
            }
        }
    }

    fn log_device_filter(&mut self, ui: &mut Ui) {
        if self.log.devices.is_empty() {
            return;
        }
        let all = self.lang.t("gui.log.all_devices");
        let current = self
            .log
            .filter
            .device
            .clone()
            .unwrap_or_else(|| all.to_owned());
        let combo = ComboBox::from_id_salt("log-device")
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.log.filter.device, None, all);
                for device in &self.log.devices {
                    let choice = Some(device.clone());
                    ui.selectable_value(&mut self.log.filter.device, choice, device);
                }
            });
        combo
            .response
            .accessible_name(self.lang.t("gui.strip.device"));
    }

    fn log_menu(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.menu_button(format!("{} {}", icon::SAVE, lang.t("gui.log.more")), |ui| {
            if ui
                .button(format!("{} {}", icon::COPY, lang.t("gui.log.copy_all")))
                .clicked()
            {
                let technical = self.settings.technical_log;
                let lines: Vec<String> = self
                    .log
                    .shown
                    .iter()
                    .map(|r| r.line(lang, technical))
                    .collect();
                ui.ctx().copy_text(lines.join("\n"));
                ui.close();
            }
            if ui.button(format!("{} TXT…", icon::SAVE)).clicked() {
                self.files.ask(Purpose::LogText);
                ui.close();
            }
            if ui.button(format!("{} JSON…", icon::SAVE)).clicked() {
                self.files.ask(Purpose::LogJson);
                ui.close();
            }
            ui.separator();
            ui.menu_button(lang.t("gui.log.sessions"), |ui| {
                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for path in self.past_sessions() {
                        let name = path
                            .file_stem()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if ui.button(&name).clicked() {
                            self.open_session(&path, name);
                            ui.close();
                        }
                    }
                });
            });
            ui.separator();
            if ui
                .button(format!("{} {}", icon::TRASH, lang.t("gui.log.clear")))
                .clicked()
            {
                self.worker.log.clear();
                self.log.selected = None;
                ui.close();
            }
        });
    }

    /// Earlier sessions. The folder is not read again for every frame.
    fn past_sessions(&mut self) -> Vec<PathBuf> {
        const FRESH: Duration = Duration::from_secs(3);
        match &self.log.sessions {
            Some((at, sessions)) if at.elapsed() < FRESH => sessions.clone(),
            _ => {
                let current = self.worker.log.session_path();
                let mut sessions =
                    rustodin_storage::Storage::new(self.worker.paths.clone()).log_sessions();
                sessions.retain(|path| Some(path) != current.as_ref());
                self.log.sessions = Some((Instant::now(), sessions.clone()));
                sessions
            }
        }
    }

    fn open_session(&mut self, path: &Path, name: String) {
        match LogView::load(path) {
            Ok(view) => {
                self.log.past = Some((name, view));
                self.log.selected = None;
            }
            Err(error) => self.problem(Diagnosis::new(
                ErrorCode::IoRead,
                Stage::Tools,
                error.to_string(),
            )),
        }
    }

    fn log_lines(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if self.log.shown.is_empty() {
            return empty(ui, lang.t("gui.log.empty"));
        }
        let technical = self.settings.technical_log;
        let font = FontId::monospace(12.0);
        let height = ui.ctx().fonts_mut(|f| f.row_height(&font));
        let dark = is_dark(ui);
        let (plain, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        let mut clicked = None;
        let mut copy = None;
        ui.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(self.log.follow)
            .show_rows(ui, height, self.log.shown.len(), |ui, range| {
                for record in &self.log.shown[range] {
                    let ink = tone(record.level).map_or(plain, |t| t.ink(dark));
                    let line = record.line(lang, technical);
                    // The time is always between the first pair of brackets.
                    let split = line.find(']').map_or(0, |i| i + 1);
                    let mut job = LayoutJob::default();
                    job.append(&line[..split], 0.0, TextFormat::simple(font.clone(), weak));
                    job.append(&line[split..], 0.0, TextFormat::simple(font.clone(), ink));
                    job.break_on_newline = false;
                    let active = self
                        .log
                        .selected
                        .as_ref()
                        .is_some_and(|s| Arc::ptr_eq(s, record));
                    let response = ui.add(Label::new(job).truncate().sense(Sense::click()));
                    if active {
                        let back = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
                        ui.painter()
                            .rect_filled(response.rect.expand(1.0), 2.0, back);
                    }
                    response.context_menu(|ui| {
                        if ui
                            .button(format!("{} {}", icon::COPY, lang.t("gui.log.copy_line")))
                            .clicked()
                        {
                            copy = Some(record.line(lang, true));
                            ui.close();
                        }
                    });
                    if response.clicked() {
                        clicked = Some((!active).then(|| Arc::clone(record)));
                    }
                }
            });
        if let Some(selection) = clicked {
            self.log.selected = selection;
        }
        if let Some(text) = copy {
            ui.ctx().copy_text(text);
        }
    }

    /// The whole selected record, since the list shortens long lines.
    fn log_details(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let Some(record) = self.log.selected.clone() else {
            return;
        };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("{} {}", icon::COPY, lang.t("gui.log.copy_line")))
                .clicked()
            {
                ui.ctx().copy_text(record.line(lang, true));
            }
            if let Some(code) = record.code {
                if ui
                    .button(format!("{} {}", icon::BOOK, lang.t("gui.open_guide")))
                    .clicked()
                {
                    self.open_guide(code.guide());
                }
                if ui.button(lang.t("gui.log.explain")).clicked() {
                    let stage = record.stage.unwrap_or(Stage::Tools);
                    let mut diagnosis =
                        Diagnosis::new(code, stage, record.details.clone().unwrap_or_default());
                    diagnosis.at = record.at;
                    self.dialogs.push(Dialog::Problem(diagnosis));
                }
            }
            if icon_button(ui, icon::CLOSE, lang.t("gui.close")).clicked() {
                self.log.selected = None;
            }
        });
        ScrollArea::vertical()
            .id_salt("log-details")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(Label::new(mono(record.line(lang, true))).wrap());
            });
    }

    pub(crate) fn export_log(&mut self, path: &Path, json: bool) {
        let result = if json {
            export_json(&self.log.shown, self.lang, path)
        } else {
            export_text(
                &self.log.shown,
                self.lang,
                self.settings.technical_log,
                path,
            )
        };
        if let Err(error) = result {
            self.problem(Diagnosis::new(
                ErrorCode::IoWrite,
                Stage::Tools,
                error.to_string(),
            ));
        }
    }
}
