//! Preferences, shortcuts and information about the program.

use eframe::egui::{
    Color32, ComboBox, Grid, Image, OpenUrl, RichText, Role, ScrollArea, Sense, Stroke, Ui,
    WidgetInfo, vec2,
};
use rustodin_app::VERSION;
use rustodin_core::Lang;
use rustodin_storage::{Accent, Settings, Theme};

use super::bars::shortcut;
use crate::desktop::EntryState;
use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::motion::{self, Spring};
use crate::theme::{bold, colors, swatch};
use crate::widgets::{Look, button, group, icon, mono, row, segmented, switch, tabs};
use crate::worker::Command;

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const SCALES: [f32; 7] = [0.75, 0.9, 1.0, 1.25, 1.5, 1.75, 2.0];

impl Rustodin {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let mut settings = self.settings.clone();
            if ui.available_width() > 820.0 {
                ui.columns_const(|[left, right]| {
                    self.appearance(left, &mut settings);
                    left.add_space(8.0);
                    self.shortcut_list(left);
                    self.behavior(right, &mut settings);
                    right.add_space(8.0);
                    self.data_settings(right, &mut settings);
                    right.add_space(8.0);
                    self.about(right);
                });
            } else {
                self.appearance(ui, &mut settings);
                ui.add_space(8.0);
                self.behavior(ui, &mut settings);
                ui.add_space(8.0);
                self.data_settings(ui, &mut settings);
                ui.add_space(8.0);
                self.shortcut_list(ui);
                ui.add_space(8.0);
                self.about(ui);
            }
            if settings != self.settings {
                let leave = !settings.simulator && self.snapshot.simulator.is_some();
                let ctx = ui.ctx().clone();
                self.change_settings(&ctx, |s| *s = settings);
                if leave {
                    self.send(Command::Simulator(None));
                }
            }
        });
    }

    fn appearance(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let lang = self.lang;
        group(ui, lang.t("gui.settings.appearance"), |ui| {
            Grid::new("appearance")
                .num_columns(2)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    language_and_colors(ui, lang, settings);

                    marked(ui, icon::SEARCH, lang.t("gui.settings.scale"));
                    let combo = ComboBox::from_id_salt("scale")
                        .width(90.0)
                        .selected_text(percent(settings.scale))
                        .show_ui(ui, |ui| {
                            for scale in SCALES {
                                ui.selectable_value(&mut settings.scale, scale, percent(scale));
                            }
                        });
                    combo.response.accessible_name(lang.t("gui.settings.scale"));
                    ui.end_row();

                    marked(ui, icon::OPTIONS, lang.t("gui.settings.mode"));
                    tabs(
                        ui,
                        &mut settings.advanced,
                        &[
                            (false, lang.t("gui.settings.beginner")),
                            (true, lang.t("gui.settings.advanced")),
                        ],
                    );
                    ui.end_row();
                });
            let hint = if settings.advanced {
                "gui.settings.advanced_hint"
            } else {
                "gui.settings.beginner_hint"
            };
            ui.weak(lang.t(hint));
            ui.add_space(4.0);
            let text = lang.t("gui.settings.animations");
            switch(ui, &mut settings.animations, text);
            let text = lang.t("gui.settings.motion_blur");
            ui.add_enabled_ui(settings.animations, |ui| {
                switch(ui, &mut settings.motion_blur, text)
                    .on_hover_text(lang.t("gui.settings.motion_blur_hint"));
            });
        });
    }

    fn behavior(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let lang = self.lang;
        let busy = self.state().is_busy();
        group(ui, lang.t("gui.settings.behavior"), |ui| {
            let text = lang.t("gui.settings.simulator");
            ui.add_enabled_ui(!busy, |ui| switch(ui, &mut settings.simulator, text));
            ui.weak(lang.t("gui.settings.simulator_hint"));
            ui.add_space(4.0);
            let text = lang.t("gui.settings.ask_download_mode");
            switch(ui, &mut settings.ask_download_mode, text)
                .on_hover_text(lang.t("gui.settings.ask_download_mode_hint"));
            let text = lang.t("gui.settings.install_logs");
            switch(ui, &mut settings.install_logs, text);
            let text = lang.t("gui.settings.notifications");
            switch(ui, &mut settings.notifications, text);
            let text = lang.t("gui.settings.technical_log");
            switch(ui, &mut settings.technical_log, text);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let text = lang.t("gui.settings.tour");
                if button(ui, Look::Tonal, icon::TIP, text).clicked() {
                    self.open_tour();
                }
                let text = lang.t("gui.settings.show_warnings");
                if settings.hide_image_warning && button(ui, Look::Tonal, icon::EYE, text).clicked()
                {
                    settings.hide_image_warning = false;
                }
                self.menu_setting(ui);
            });
        });
    }

    /// Only in the AppImage, and only for an entry that Rustodin made.
    fn menu_setting(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let (key, add) = match &self.menu {
            Some((_, EntryState::Missing)) => ("gui.menu.add", true),
            Some((_, EntryState::Ours)) => ("gui.menu.remove", false),
            _ => return,
        };
        if button(ui, Look::Tonal, icon::PHONE, lang.t(key))
            .on_hover_text(lang.t("gui.menu.about"))
            .clicked()
        {
            self.change_menu(add);
        }
    }

    fn data_settings(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let lang = self.lang;
        group(ui, lang.t("gui.settings.data"), |ui| {
            let text = lang.t("gui.settings.hide_identifiers");
            switch(ui, &mut settings.hide_identifiers, text);
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.t("gui.settings.folder"));
                let none = lang.t("gui.settings.folder_none").to_owned();
                ui.label(mono(
                    settings
                        .firmware_folder
                        .as_ref()
                        .map_or(none, |f| f.display().to_string()),
                ));
                if button(ui, Look::Tonal, icon::FOLDER, lang.t("gui.settings.choose")).clicked() {
                    self.files.ask(Purpose::FirmwareFolder);
                }
                if settings.firmware_folder.is_some()
                    && button(ui, Look::Tonal, "", lang.t("gui.settings.remove")).clicked()
                {
                    settings.firmware_folder = None;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.t("gui.settings.storage"));
                ui.label(mono(self.worker.paths.root.display().to_string()));
            });
            let portable = if self.worker.paths.portable {
                "gui.settings.portable"
            } else {
                "gui.settings.installed"
            };
            ui.weak(lang.t(portable));
            ui.weak(format!("{} {}", icon::LOCK, lang.t("gui.settings.private")));
        });
    }

    fn shortcut_list(&self, ui: &mut Ui) {
        let lang = self.lang;
        group(ui, lang.t("gui.shortcuts.title"), |ui| {
            Grid::new("shortcuts")
                .num_columns(2)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    let mut list = vec![
                        (shortcut(ui, "O"), "gui.slots.open_files"),
                        (shortcut(ui, "Shift+O"), "gui.slots.open_folder"),
                        (shortcut(ui, "1…6"), "gui.shortcuts.pages"),
                        (shortcut(ui, "F"), "gui.shortcuts.search"),
                        ("F1".to_owned(), "gui.page.guide"),
                        ("F5".to_owned(), "gui.tools.refresh"),
                        ("F6".to_owned(), "gui.action.analyze"),
                        (shortcut(ui, "Enter"), "gui.shortcuts.start"),
                        ("Esc".to_owned(), "gui.shortcuts.close"),
                    ];
                    if self.settings.simulator {
                        list.push(("F7".to_owned(), "gui.action.simulate"));
                    }
                    for (keys, key) in list {
                        ui.label(mono(keys));
                        ui.label(lang.t(key));
                        ui.end_row();
                    }
                });
        });
    }

    fn about(&self, ui: &mut Ui) {
        let lang = self.lang;
        group(ui, lang.t("gui.about.title"), |ui| {
            ui.horizontal(|ui| {
                if let Some(logo) = &self.logo {
                    ui.add(Image::new(logo).fit_to_exact_size(vec2(64.0, 64.0)));
                }
                ui.vertical(|ui| {
                    ui.label(bold(format!("Rustodin {VERSION}")).size(16.0));
                    ui.label(lang.t("gui.about.tagline"));
                });
            });
            ui.add_space(3.0);
            ui.label(lang.t("gui.about.independent"));
            Grid::new("about")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let system = format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH);
                    row(ui, lang.t("gui.about.system"), system);
                });
            ui.horizontal_wrapped(|ui| {
                // Opens the browser. Rustodin itself never looks for updates.
                if button(ui, Look::Tonal, "", lang.t("gui.about.releases")).clicked() {
                    ui.ctx()
                        .open_url(OpenUrl::new_tab(format!("{REPOSITORY}/releases")));
                }
                if button(ui, Look::Tonal, "", lang.t("gui.about.project")).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(REPOSITORY));
                }
            });
            ui.weak(lang.t("gui.about.updates"));
        });
    }
}

/// The choices that the welcome also shows, as rows of a grid.
pub(super) fn language_and_colors(ui: &mut Ui, lang: Lang, settings: &mut Settings) {
    marked(ui, icon::LANGUAGE, lang.t("gui.settings.language"));
    let system = lang.t("gui.settings.system");
    let combo = ComboBox::from_id_salt("language")
        .width(180.0)
        .selected_text(settings.language.map_or(system, Lang::native_name))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut settings.language, None, system);
            for option in Lang::ALL {
                let name = option.native_name();
                ui.selectable_value(&mut settings.language, Some(option), name);
            }
        });
    combo
        .response
        .accessible_name(lang.t("gui.settings.language"));
    ui.end_row();

    marked(ui, icon::SYSTEM, lang.t("gui.settings.theme"));
    segmented(
        ui,
        &mut settings.theme,
        &[
            (Theme::System, icon::SYSTEM, system),
            (Theme::Light, icon::LIGHT, lang.t("gui.settings.light")),
            (Theme::Dark, icon::DARK, lang.t("gui.settings.dark")),
        ],
    );
    ui.end_row();

    marked(ui, icon::PALETTE, lang.t("gui.settings.accent"));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for accent in Accent::ALL {
            accent_button(ui, lang, &mut settings.accent, accent);
        }
    });
    ui.end_row();
}

fn marked(ui: &mut Ui, mark: &str, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(mark).color(colors(ui).primary).size(16.0));
        ui.label(text);
    });
}

fn accent_button(ui: &mut Ui, lang: Lang, chosen: &mut Accent, accent: Accent) {
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let (name, active) = (lang.t(accent.key()), *chosen == accent);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, name));
    let how = motion::switched(ui.ctx(), response.id, active, Spring::FAST);
    let painter = ui.painter();
    let radius = eframe::egui::lerp(14.0..=11.0, how);
    painter.circle_filled(rect.center(), radius, swatch(accent));
    if active || response.has_focus() {
        let line = Stroke::new(2.0, colors(ui).on_surface);
        painter.circle_stroke(rect.center(), 15.0, line);
    }
    if active {
        painter.text(
            rect.center(),
            eframe::egui::Align2::CENTER_CENTER,
            icon::CHECK,
            eframe::egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
    if response.on_hover_text(name).clicked() {
        *chosen = accent;
    }
}

fn percent(scale: f32) -> String {
    format!("{:.0}%", scale * 100.0)
}
