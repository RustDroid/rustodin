mod bars;
mod device;
mod firmware;
mod flash;
mod guide;
mod log;
mod options;
mod pit;
mod settings;
mod sideload;
mod welcome;

pub(crate) use device::DevicePanel;
pub(crate) use firmware::FirmwarePanel;
pub(crate) use flash::{step_look, verdict_banner};
pub(crate) use guide::GuidePanel;
pub(crate) use log::LogPanel;
pub(crate) use sideload::{fit_line, package_facts};

use eframe::egui::Ui;

use crate::gui::{Page, Rustodin, SideTab};
use crate::theme::colors;
use crate::widgets::{card, icon, segmented};

impl Rustodin {
    /// The log and the options, next to the pages that act on a device.
    pub(crate) fn side_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let fill = colors(ui).card();
        card(ui, fill, |ui| {
            segmented(
                ui,
                &mut self.side,
                &[
                    (SideTab::Log, icon::LOG, lang.t("gui.tab.log")),
                    (SideTab::Options, icon::OPTIONS, lang.t("gui.tab.options")),
                    (SideTab::Pit, icon::TABLE, "PIT"),
                ],
            );
            ui.add_space(4.0);
            match self.side {
                SideTab::Log => self.log_tab(ui),
                SideTab::Options => self.options_tab(ui),
                SideTab::Pit => self.pit_tab(ui),
            }
        });
    }

    pub(crate) fn page_view(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Flash => self.flash_page(ui),
            Page::Sideload => self.sideload_page(ui),
            Page::Device => self.device_page(ui),
            Page::Firmware => self.firmware_page(ui),
            Page::Guide => self.guide_page(ui),
            Page::Settings => self.settings_page(ui),
        }
    }
}
