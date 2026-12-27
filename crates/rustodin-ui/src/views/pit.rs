//! Read-only view of the partition table.

use eframe::egui::{Grid, ScrollArea, Ui};
use rustodin_core::{ConnectionMode, format};
use rustodin_pit::Pit;

use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::widgets::{action, empty, icon, mono, toned};
use crate::worker::Command;

impl Rustodin {
    pub(crate) fn pit_tab(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let busy = snapshot.state.is_busy();
        let download = snapshot
            .device
            .as_ref()
            .is_some_and(|d| d.mode == ConnectionMode::Download);
        let why = |ok: bool, key: &str| {
            if busy {
                Err(lang.t("gui.why.busy"))
            } else if ok {
                Ok(())
            } else {
                Err(lang.t(key))
            }
        };
        ui.horizontal_wrapped(|ui| {
            let read = format!("{} {}", icon::PHONE, lang.t("gui.pit.read"));
            if action(
                ui,
                why(download, "gui.why.download_mode"),
                &read,
                lang.t("gui.pit.read_hint"),
            ) {
                self.send(Command::ReadPit);
            }
            let open = format!("{} {}", icon::FOLDER, lang.t("gui.pit.open"));
            if action(ui, why(true, ""), &open, lang.t("gui.pit.open_hint")) {
                self.files.ask(Purpose::OpenPit);
            }
            let save = format!("{} {}", icon::SAVE, lang.t("gui.pit.save"));
            let has = snapshot.device_pit_raw.is_some();
            if action(
                ui,
                why(has, "gui.why.no_pit"),
                &save,
                lang.t("gui.pit.save_hint"),
            ) {
                self.files.ask(Purpose::SavePit);
            }
        });
        let Some((pit, from_device)) = snapshot.any_pit() else {
            return empty(ui, lang.t("gui.pit.empty"));
        };
        let origin = if from_device {
            "gui.pit.from_device"
        } else {
            "gui.pit.from_file"
        };
        ui.label(bold(lang.t(origin)));
        ui.weak(format!(
            "{} {} · {}",
            pit.gang_name,
            pit.project_name,
            pit.entries.len()
        ));
        if let (Some(device), Some((_, own))) = (&snapshot.device_pit, &snapshot.firmware.pit) {
            let differences = device.differences(own);
            if differences.is_empty() {
                toned(ui, Tone::Green, icon::OK, lang.t("gui.pit.same"));
            } else {
                let text = lang.tf("gui.pit.different", &[("names", &differences.join(", "))]);
                toned(ui, Tone::Amber, icon::WARNING, &text);
            }
        }
        ui.weak(lang.t("gui.pit.read_only"));
        ui.add_space(3.0);
        self.pit_table(ui, pit);
    }

    fn pit_table(&self, ui: &mut Ui, pit: &Pit) {
        let lang = self.lang;
        let advanced = self.settings.advanced;
        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            Grid::new("pit")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for key in [
                        "gui.pit.id",
                        "gui.pit.partition",
                        "gui.pit.file",
                        "gui.pit.limit",
                    ] {
                        ui.label(bold(lang.t(key)));
                    }
                    if advanced {
                        for key in [
                            "gui.pit.storage",
                            "gui.pit.start",
                            "gui.pit.blocks",
                            "gui.pit.attributes",
                        ] {
                            ui.label(bold(lang.t(key)));
                        }
                    }
                    ui.end_row();
                    for entry in &pit.entries {
                        ui.label(mono(entry.id.to_string()));
                        ui.label(&entry.name);
                        ui.label(if entry.file_name.is_empty() {
                            "—"
                        } else {
                            &entry.file_name
                        });
                        let limit = entry.capacity_upper_bound(pit.version);
                        ui.label(
                            limit.map_or_else(
                                || "—".to_owned(),
                                |l| format!("≤ {}", format::bytes(l)),
                            ),
                        );
                        if advanced {
                            ui.label(entry.device_type_label(pit.version));
                            ui.label(mono(entry.block_size_or_start.to_string()));
                            ui.label(mono(entry.block_count.to_string()));
                            ui.label(mono(format!(
                                "{:#x}/{:#x}",
                                entry.attributes, entry.update_attributes
                            )));
                        }
                        ui.end_row();
                    }
                });
        });
    }
}
