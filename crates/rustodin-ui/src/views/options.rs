//! Options of the flash, the simulator and the advanced area.

use eframe::egui::{ComboBox, ScrollArea, Ui};
use rustodin_simulator::Scenario;

use crate::dialogs::{Afterwards, Dialog};
use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::widgets::{Look, button_if, icon, notice, switch, toned};
use crate::worker::Command;

/// Options of Odin that Rustodin does not have, so that nobody looks for them
/// in vain or thinks they are active.
const UNAVAILABLE: [&str; 5] = [
    "gui.options.repartition",
    "gui.options.nand_erase",
    "gui.options.reset_count",
    "gui.options.tflash",
    "gui.options.bootloader_update",
];

impl Rustodin {
    pub(crate) fn options_tab(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.flash_options(ui);
            ui.add_space(10.0);
            if self.settings.simulator {
                self.simulator_options(ui);
                ui.add_space(10.0);
            }
            self.advanced_options(ui);
        });
    }

    fn flash_options(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut settings = self.settings.clone();
        section(ui, lang.t("gui.options.flash"), |ui| {
            switch(
                ui,
                &mut settings.auto_reboot,
                lang.t("gui.options.auto_reboot"),
            )
            .on_hover_text(lang.t("gui.options.auto_reboot_hint"));
            switch(
                ui,
                &mut settings.reset_after,
                lang.t("gui.options.reset_after"),
            )
            .on_hover_text(lang.t("gui.options.reset_after_hint"));
        });
        if settings != self.settings {
            let ctx = ui.ctx().clone();
            self.change_settings(&ctx, |s| *s = settings);
        }
    }

    fn simulator_options(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let busy = self.state().is_busy();
        section(ui, lang.t("gui.simulator.title"), |ui| {
            ui.label(lang.t("gui.simulator.about"));
            ui.add_enabled_ui(!busy, |ui| {
                let current = self.snapshot.simulator;
                let mut chosen = current;
                let off = lang.t("gui.simulator.off");
                let combo = ComboBox::from_id_salt("scenario")
                    .width(ui.available_width().min(300.0))
                    .selected_text(current.map_or(off, |s| lang.t(s.key())))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, None, off);
                        for scenario in Scenario::ALL {
                            ui.selectable_value(
                                &mut chosen,
                                Some(scenario),
                                lang.t(scenario.key()),
                            );
                        }
                    });
                combo
                    .response
                    .accessible_name(lang.t("gui.simulator.title"));
                if chosen != current {
                    self.send(Command::Simulator(chosen));
                }
                let text = lang.t("gui.simulator.samples");
                let hint = lang.t("gui.simulator.samples_hint");
                if button_if(ui, current.is_some(), Look::Tonal, icon::FOLDER, text)
                    .on_hover_text(hint)
                    .clicked()
                {
                    let corrupt = current == Some(Scenario::CorruptFile);
                    self.send(Command::LoadSamples { corrupt });
                }
            });
            ui.weak(lang.t("gui.simulator.warning"));
        });
    }

    fn advanced_options(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.collapsing(
            format!("{} {}", icon::WARNING, lang.t("gui.options.advanced")),
            |ui| {
                notice(ui, Tone::Amber, icon::WARNING, |ui| {
                    ui.label(lang.t("gui.options.hardware_about"))
                });
                let mut allowed = self.settings.hardware_flash;
                let busy = self.state().is_busy();
                ui.add_enabled_ui(!busy, |ui| {
                    if switch(ui, &mut allowed, lang.t("gui.options.hardware")).changed() {
                        if allowed {
                            // Turning it on needs a confirmation. Turning it off does not.
                            self.dialogs.push(Dialog::AllowHardware {
                                understood: false,
                                then: Afterwards::Nothing,
                            });
                        } else {
                            let ctx = ui.ctx().clone();
                            self.change_settings(&ctx, |s| s.hardware_flash = false);
                        }
                    }
                });
                if self.settings.hardware_flash {
                    toned(
                        ui,
                        Tone::Red,
                        icon::WARNING,
                        lang.t("gui.options.hardware_on"),
                    );
                }
                ui.separator();
                ui.label(lang.t("gui.options.unavailable"));
                for key in UNAVAILABLE {
                    ui.add_enabled_ui(false, |ui| {
                        switch(ui, &mut false, lang.t(key))
                            .on_disabled_hover_text(lang.t("gui.options.unavailable_hint"));
                    });
                }
            },
        );
    }
}

/// A title inside the card of the panel.
fn section(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    ui.label(bold(title).size(14.0));
    content(ui);
}
