//! Preferences, shortcuts and information about the program.

use eframe::egui::{ComboBox, Grid, Image, OpenUrl, ScrollArea, Ui, vec2};
use rustodin_app::VERSION;
use rustodin_core::Lang;
use rustodin_storage::Theme;

use super::bars::shortcut;
use crate::desktop::EntryState;
use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::bold;
use crate::widgets::{group, icon, mono, row};

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const SCALES: [f32; 7] = [0.75, 0.9, 1.0, 1.25, 1.5, 1.75, 2.0];

impl Rustodin {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.preferences(ui);
            ui.add_space(6.0);
            self.data_settings(ui);
            ui.add_space(6.0);
            self.shortcut_list(ui);
            ui.add_space(6.0);
            self.about(ui);
        });
    }

    fn preferences(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut settings = self.settings.clone();
        group(ui, lang.t("gui.settings.appearance"), |ui| {
            Grid::new("appearance")
                .num_columns(2)
                .spacing([14.0, 7.0])
                .show(ui, |ui| {
                    ui.label(lang.t("gui.settings.language"));
                    let system = lang.t("gui.settings.system");
                    let combo = ComboBox::from_id_salt("language")
                        .width(180.0)
                        .selected_text(settings.language.map_or(system, Lang::native_name))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut settings.language, None, system);
                            for option in Lang::ALL {
                                ui.selectable_value(
                                    &mut settings.language,
                                    Some(option),
                                    option.native_name(),
                                );
                            }
                        });
                    combo
                        .response
                        .accessible_name(lang.t("gui.settings.language"));
                    ui.end_row();

                    ui.label(lang.t("gui.settings.theme"));
                    ui.horizontal(|ui| {
                        for (theme, key) in [
                            (Theme::System, "gui.settings.system"),
                            (Theme::Light, "gui.settings.light"),
                            (Theme::Dark, "gui.settings.dark"),
                        ] {
                            ui.selectable_value(&mut settings.theme, theme, lang.t(key));
                        }
                    });
                    ui.end_row();

                    ui.label(lang.t("gui.settings.scale"));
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

                    ui.label(lang.t("gui.settings.mode"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut settings.advanced,
                            false,
                            lang.t("gui.settings.beginner"),
                        )
                        .on_hover_text(lang.t("gui.settings.beginner_hint"));
                        ui.selectable_value(
                            &mut settings.advanced,
                            true,
                            lang.t("gui.settings.advanced"),
                        )
                        .on_hover_text(lang.t("gui.settings.advanced_hint"));
                    });
                    ui.end_row();
                });
            ui.checkbox(
                &mut settings.notifications,
                lang.t("gui.settings.notifications"),
            );
            ui.checkbox(
                &mut settings.technical_log,
                lang.t("gui.settings.technical_log"),
            );
            if settings.hide_image_warning
                && ui.button(lang.t("gui.settings.show_warnings")).clicked()
            {
                settings.hide_image_warning = false;
            }
            self.menu_setting(ui);
        });
        if settings != self.settings {
            let ctx = ui.ctx().clone();
            self.change_settings(&ctx, |s| *s = settings);
        }
    }

    /// Only in the AppImage, and only for an entry that Rustodin made.
    fn menu_setting(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let (key, add) = match &self.menu {
            Some((_, EntryState::Missing)) => ("gui.menu.add", true),
            Some((_, EntryState::Ours)) => ("gui.menu.remove", false),
            _ => return,
        };
        if ui
            .button(lang.t(key))
            .on_hover_text(lang.t("gui.menu.about"))
            .clicked()
        {
            self.change_menu(add);
        }
    }

    fn data_settings(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut settings = self.settings.clone();
        group(ui, lang.t("gui.settings.data"), |ui| {
            ui.checkbox(
                &mut settings.hide_identifiers,
                lang.t("gui.settings.hide_identifiers"),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.t("gui.settings.folder"));
                let none = lang.t("gui.settings.folder_none").to_owned();
                ui.label(mono(
                    settings
                        .firmware_folder
                        .as_ref()
                        .map_or(none, |f| f.display().to_string()),
                ));
                if ui
                    .button(format!(
                        "{} {}",
                        icon::FOLDER,
                        lang.t("gui.settings.choose")
                    ))
                    .clicked()
                {
                    self.files.ask(Purpose::FirmwareFolder);
                }
                if settings.firmware_folder.is_some()
                    && ui.button(lang.t("gui.settings.remove")).clicked()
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
        if settings != self.settings {
            let ctx = ui.ctx().clone();
            self.change_settings(&ctx, |s| *s = settings);
        }
    }

    fn shortcut_list(&self, ui: &mut Ui) {
        let lang = self.lang;
        group(ui, lang.t("gui.shortcuts.title"), |ui| {
            Grid::new("shortcuts")
                .num_columns(2)
                .striped(true)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    for (keys, key) in [
                        (shortcut(ui, "O"), "gui.slots.open_files"),
                        (shortcut(ui, "Shift+O"), "gui.slots.open_folder"),
                        (shortcut(ui, "1…5"), "gui.shortcuts.pages"),
                        (shortcut(ui, "F"), "gui.shortcuts.search"),
                        ("F1".to_owned(), "gui.page.guide"),
                        ("F5".to_owned(), "gui.tools.refresh"),
                        ("F6".to_owned(), "gui.action.analyze"),
                        ("F7".to_owned(), "gui.action.simulate"),
                        (shortcut(ui, "Enter"), "gui.shortcuts.start"),
                        ("Esc".to_owned(), "gui.shortcuts.close"),
                    ] {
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
                if ui.button(lang.t("gui.about.releases")).clicked() {
                    ui.ctx()
                        .open_url(OpenUrl::new_tab(format!("{REPOSITORY}/releases")));
                }
                if ui.button(lang.t("gui.about.project")).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(REPOSITORY));
                }
            });
            ui.weak(lang.t("gui.about.updates"));
        });
    }
}

fn percent(scale: f32) -> String {
    format!("{:.0}%", scale * 100.0)
}
