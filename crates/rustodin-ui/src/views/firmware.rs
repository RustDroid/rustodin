//! Comparison, contents, library, checksums and history.

use std::collections::BTreeMap;
use std::sync::Arc;

use eframe::egui::{Button, Grid, ProgressBar, Rect, RichText, ScrollArea, TextEdit, Ui, vec2};
use rustodin_app::Snapshot;
use rustodin_core::{DeviceFact, FirmwareFact, Slot};
use rustodin_firmware::Compression;
use rustodin_storage::OperationResult;

use crate::dialogs::Dialog;
use crate::files::Purpose;
use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::widgets::{
    empty, group, icon, icon_button, is_dark, mono, origin, tabs, tinted, toned, truncated,
};
use crate::worker::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Compare,
    Contents,
    Library,
    Checksum,
    History,
}

#[derive(Debug)]
pub(crate) struct FirmwarePanel {
    tab: Tab,
    slot: Option<Slot>,
    expected: String,
    /// Height of one file of the library, known after the first one is drawn.
    row: Option<f32>,
}

impl Default for FirmwarePanel {
    fn default() -> Self {
        Self {
            tab: Tab::Compare,
            slot: None,
            expected: String::new(),
            row: None,
        }
    }
}

/// How the firmware compares with the device in one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Same,
    Newer,
    Older,
    Different,
    Unknown,
}

impl Relation {
    const fn look(self) -> (Tone, &'static str, &'static str) {
        match self {
            Self::Same => (Tone::Green, "=", "gui.compare.same"),
            Self::Newer => (Tone::Blue, icon::UP, "gui.compare.newer"),
            Self::Older => (Tone::Red, icon::DOWN, "gui.compare.older"),
            Self::Different => (Tone::Amber, "≠", "gui.compare.different"),
            Self::Unknown => (Tone::Grey, icon::UNKNOWN, "gui.compare.unknown"),
        }
    }
}

/// Facts that exist on both sides. The flag says whether a larger value is newer.
const PAIRS: [(DeviceFact, FirmwareFact, bool); 8] = [
    (DeviceFact::Model, FirmwareFact::Model, false),
    (
        DeviceFact::AndroidVersion,
        FirmwareFact::AndroidVersion,
        true,
    ),
    (DeviceFact::OneUi, FirmwareFact::OneUi, true),
    (
        DeviceFact::BootloaderRevision,
        FirmwareFact::BootloaderRevision,
        true,
    ),
    (DeviceFact::SecurityPatch, FirmwareFact::SecurityPatch, true),
    (DeviceFact::Csc, FirmwareFact::Csc, false),
    (DeviceFact::BuildNumber, FirmwareFact::BuildNumber, false),
    (DeviceFact::Codename, FirmwareFact::Codename, false),
];

fn relation(device: Option<&str>, firmware: Option<&str>, ordered: bool) -> Relation {
    let (Some(device), Some(firmware)) = (device, firmware) else {
        return Relation::Unknown;
    };
    if device == firmware {
        return Relation::Same;
    }
    if !ordered {
        return Relation::Different;
    }
    let key = |text: &str| -> Vec<u32> {
        // "14", "6.1" and "2025-06-01" compare by their numbers. The bootloader
        // revision continues with letters after 9.
        text.split(['.', '-'])
            .map(|part| {
                part.parse()
                    .ok()
                    .or_else(|| u32::from_str_radix(part, 36).ok())
                    .unwrap_or(0)
            })
            .collect()
    };
    match key(firmware).cmp(&key(device)) {
        std::cmp::Ordering::Greater => Relation::Newer,
        std::cmp::Ordering::Less => Relation::Older,
        std::cmp::Ordering::Equal => Relation::Same,
    }
}

impl Rustodin {
    pub(crate) fn firmware_page(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let snapshot = Arc::clone(&self.snapshot);
        let before = self.firmware.tab;
        tabs(
            ui,
            &mut self.firmware.tab,
            &[
                (Tab::Compare, lang.t("gui.compare.title")),
                (Tab::Contents, lang.t("gui.contents.title")),
                (Tab::Library, lang.t("gui.library.title")),
                (Tab::Checksum, lang.t("gui.checksum.title")),
                (Tab::History, lang.t("gui.history.title")),
            ],
        );
        if self.firmware.tab == Tab::Library && before != Tab::Library {
            // Files may have been moved since the last time.
            self.send(Command::ListLibrary);
        }
        ui.add_space(4.0);
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| match self.firmware.tab {
                Tab::Compare => self.compare(ui, &snapshot),
                Tab::Contents => self.contents(ui, &snapshot),
                Tab::Library => self.library(ui, &snapshot),
                Tab::Checksum => self.checksum(ui),
                Tab::History => self.past_operations(ui),
            });
    }

    fn compare(&self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        group(ui, lang.t("gui.compare.title"), |ui| {
            let dark = is_dark(ui);
            Grid::new("compare")
                .num_columns(4)
                .striped(true)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for key in [
                        "gui.compare.info",
                        "gui.compare.device",
                        "gui.compare.firmware",
                        "gui.compare.result",
                    ] {
                        ui.label(bold(lang.t(key)));
                    }
                    ui.end_row();
                    for (on_device, in_firmware, ordered) in PAIRS {
                        let device = snapshot
                            .device
                            .as_ref()
                            .and_then(|d| d.facts.get(&on_device));
                        let firmware = snapshot.firmware_fact(in_firmware);
                        ui.label(lang.t(on_device.key()));
                        for value in [device, firmware] {
                            ui.horizontal(|ui| match value {
                                Some(value) => {
                                    ui.label(&value.value);
                                    origin(ui, lang, value);
                                }
                                None => {
                                    ui.weak(lang.t("gui.unavailable"));
                                }
                            });
                        }
                        let result = relation(
                            device.map(|v| v.value.as_str()),
                            firmware.map(|v| v.value.as_str()),
                            ordered,
                        );
                        let (tone, mark, key) = result.look();
                        ui.label(tinted(format!("{mark} {}", lang.t(key)), tone.ink(dark)));
                        ui.end_row();
                    }
                });
            ui.weak(lang.t("gui.compare.note"));
        });
    }

    fn contents(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let slots: Vec<Slot> = snapshot.firmware.slots.keys().copied().collect();
        let Some(first) = slots.first() else {
            return empty(ui, lang.t("gui.contents.empty"));
        };
        let mut slot = self
            .firmware
            .slot
            .filter(|s| slots.contains(s))
            .unwrap_or(*first);
        let labels: Vec<(Slot, &str)> = slots.iter().map(|s| (*s, s.label())).collect();
        tabs(ui, &mut slot, &labels);
        self.firmware.slot = Some(slot);
        let Some(package) = snapshot.package(slot) else {
            return;
        };
        let pit = snapshot.any_pit().map(|(pit, _)| pit);
        group(ui, &package.file_name(), |ui| {
            ui.weak(format!(
                "{} · {}",
                package.format.label(),
                lang.bytes(package.len)
            ));
            ScrollArea::horizontal().show(ui, |ui| {
                Grid::new("contents")
                    .striped(true)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for key in [
                            "gui.contents.image",
                            "gui.contents.type",
                            "gui.contents.stored",
                            "gui.contents.expanded",
                            "gui.contents.partition",
                        ] {
                            ui.label(bold(lang.t(key)));
                        }
                        ui.end_row();
                        for image in &package.images {
                            let name = mono(&image.name);
                            ui.label(if image.flashable { name } else { name.weak() });
                            let packed = if image.compression == Compression::Lz4 {
                                " · LZ4"
                            } else {
                                ""
                            };
                            ui.label(format!("{}{packed}", image.content.label()));
                            ui.label(lang.bytes(image.stored_len));
                            ui.label(
                                image
                                    .image_len
                                    .map_or_else(|| "?".to_owned(), |len| lang.bytes(len)),
                            );
                            let target = pit.and_then(|p| {
                                p.target_for(rustodin_firmware::classify::plain_name(&image.name))
                            });
                            ui.label(match target {
                                _ if !image.flashable => lang.t("gui.contents.not_written"),
                                Some(entry) => &entry.name,
                                None => "—",
                            });
                            ui.end_row();
                        }
                    });
            });
        });
    }

    fn library(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let lang = self.lang;
        let busy = snapshot.state.is_busy();
        ui.horizontal_wrapped(|ui| {
            let scan = Button::new(format!("{} {}", icon::SEARCH, lang.t("gui.library.scan")));
            if ui
                .add_enabled(!busy, scan)
                .on_hover_text(lang.t("gui.library.scan_hint"))
                .clicked()
            {
                self.files.ask(Purpose::ScanFolder);
            }
            if let Some(folder) = self.settings.firmware_folder.clone() {
                let again = Button::new(lang.t("gui.library.scan_mine"));
                if ui
                    .add_enabled(!busy, again)
                    .on_hover_text(folder.display().to_string())
                    .clicked()
                {
                    self.send(Command::ScanFolder(folder));
                }
            }
        });
        if self.library.is_empty() {
            return empty(ui, lang.t("gui.library.empty"));
        }
        let mut command = None;
        for file in &self.library {
            let entry = &file.entry;
            // What is scrolled out of view only takes its space. With hundreds
            // of files, drawing all of them makes the window slow.
            if let Some(height) = self.firmware.row {
                let size = vec2(ui.available_width(), height);
                if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
                    ui.allocate_space(size);
                    ui.add_space(3.0);
                    continue;
                }
            }
            let drawn = ui.push_id(&entry.path, |ui| {
                group(ui, "", |ui| {
                    ui.horizontal(|ui| {
                        let star = if entry.favorite {
                            icon::STAR
                        } else {
                            icon::STAR_EMPTY
                        };
                        if icon_button(ui, star, lang.t("gui.library.favorite")).clicked() {
                            command = Some(Command::Favorite(entry.path.clone()));
                        }
                        let load = Button::new(lang.t("gui.library.load"));
                        if ui.add_enabled(!busy && file.present, load).clicked() {
                            command = Some(Command::Load(vec![entry.path.clone()]));
                        }
                        if icon_button(ui, icon::TRASH, lang.t("gui.library.forget")).clicked() {
                            command = Some(Command::Forget(entry.path.clone()));
                        }
                        let name = entry
                            .path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        truncated(ui, bold(name), &entry.path.display().to_string());
                    });
                    let mut parts = vec![entry.kind.label().to_owned(), lang.bytes(entry.len)];
                    parts.extend(entry.version.clone());
                    parts.extend(entry.android.as_ref().map(|a| format!("Android {a}")));
                    parts.extend(entry.security_patch.clone());
                    parts.push(entry.seen.format("%Y-%m-%d").to_string());
                    // Every row has the same three lines, so they are all of the
                    // same height.
                    let parts = parts.join(" · ");
                    truncated(ui, RichText::new(&parts).weak(), &parts);
                    let (tone, mark, key) = if !file.present {
                        (Tone::Amber, icon::WARNING, "gui.library.missing")
                    } else if entry.verified {
                        (Tone::Green, icon::OK, "gui.library.verified")
                    } else {
                        (Tone::Grey, icon::UNKNOWN, "gui.integrity.not_checked")
                    };
                    toned(ui, tone, mark, lang.t(key));
                });
            });
            self.firmware.row = Some(drawn.response.rect.height());
            ui.add_space(3.0);
        }
        if let Some(command) = command {
            self.send(command);
        }
    }

    fn checksum(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        group(ui, lang.t("gui.checksum.title"), |ui| {
            ui.label(lang.t("gui.checksum.about"));
            if ui
                .button(format!(
                    "{} {}",
                    icon::FOLDER,
                    lang.t("gui.checksum.choose")
                ))
                .clicked()
            {
                self.files.ask(Purpose::Hash);
            }
            let Some(task) = &self.hash else { return };
            ui.add_space(4.0);
            ui.label(bold(task.path.display().to_string()));
            let Some(hashes) = &task.result else {
                ui.add(ProgressBar::new(task.fraction()).show_percentage());
                return;
            };
            ui.weak(lang.bytes(hashes.len));
            for (name, value) in [("MD5", &hashes.md5), ("SHA-256", &hashes.sha256)] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(name));
                    if icon_button(ui, icon::COPY, &format!("{} {name}", lang.t("gui.copy")))
                        .clicked()
                    {
                        ui.ctx().copy_text(value.clone());
                    }
                    ui.label(mono(value));
                });
            }
            ui.add_space(4.0);
            ui.label(lang.t("gui.checksum.compare"));
            ui.add(TextEdit::singleline(&mut self.firmware.expected).desired_width(f32::INFINITY))
                .accessible_name(lang.t("gui.checksum.compare"));
            let expected = self.firmware.expected.trim().to_lowercase();
            if !expected.is_empty() {
                if expected == hashes.md5 || expected == hashes.sha256 {
                    toned(ui, Tone::Green, icon::OK, lang.t("gui.checksum.equal"));
                } else {
                    toned(ui, Tone::Red, icon::FAIL, lang.t("gui.checksum.different"));
                }
            }
        });
    }

    fn past_operations(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if self.history.is_empty() {
            return empty(ui, lang.t("gui.history.empty"));
        }
        let dark = is_dark(ui);
        // Simulated devices are not devices the user owns.
        let mut devices: BTreeMap<&str, usize> = BTreeMap::new();
        for entry in &self.history {
            if entry.operation != rustodin_storage::Operation::SimulatedFlash
                && let Some(model) = entry
                    .model
                    .as_deref()
                    .filter(|m| *m != rustodin_simulator::MODEL)
            {
                *devices.entry(model).or_default() += 1;
            }
        }
        if !devices.is_empty() {
            group(ui, lang.t("gui.history.devices"), |ui| {
                for (model, count) in devices {
                    ui.label(lang.tf(
                        "gui.history.device",
                        &[("model", model), ("count", &count.to_string())],
                    ));
                }
            });
            ui.add_space(6.0);
        }
        group(ui, lang.t("gui.history.operations"), |ui| {
            Grid::new("history")
                .striped(true)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    for entry in &self.history {
                        let ok = entry.result == OperationResult::Success;
                        let (tone, text) = if ok {
                            (Tone::Green, "PASS")
                        } else {
                            (Tone::Red, "FAIL")
                        };
                        let mark = if ok { icon::OK } else { icon::FAIL };
                        ui.label(tinted(format!("{mark} {text}"), tone.ink(dark)));
                        ui.label(entry.at.format("%Y-%m-%d %H:%M").to_string());
                        let files: Vec<String> = entry
                            .files
                            .iter()
                            .map(|(s, f)| format!("{s}: {f}"))
                            .collect();
                        ui.horizontal(|ui| {
                            ui.label(lang.t(entry.operation.key()))
                                .on_hover_text(files.join("\n"));
                            if entry.unrecognized {
                                let ink = Tone::Amber.ink(dark);
                                ui.label(tinted(icon::WARNING, ink))
                                    .on_hover_text(lang.t("gui.history.unrecognized"));
                            }
                        });
                        ui.label(entry.model.as_deref().unwrap_or("—"));
                        ui.label(entry.firmware.as_deref().unwrap_or("—"));
                        ui.label(entry.code.map(|c| c.to_string()).unwrap_or_default());
                        ui.end_row();
                    }
                });
        });
        ui.add_space(4.0);
        if ui
            .button(format!("{} {}", icon::TRASH, lang.t("gui.history.clear")))
            .clicked()
        {
            self.dialogs.push(Dialog::ClearHistory);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        let compare = |d, f| relation(Some(d), Some(f), true);
        assert_eq!(compare("9", "14"), Relation::Newer);
        assert_eq!(compare("9", "A"), Relation::Newer);
        assert_eq!(compare("A", "9"), Relation::Older);
        assert_eq!(compare("6.1", "6.1.1"), Relation::Newer);
        assert_eq!(compare("2025-06-01", "2025-01-01"), Relation::Older);
        assert_eq!(
            relation(Some("ZTO"), Some("OXM"), false),
            Relation::Different
        );
        assert_eq!(relation(None, Some("14"), true), Relation::Unknown);
    }
}
