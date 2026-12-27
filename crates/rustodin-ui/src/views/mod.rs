mod bars;
mod device;
mod firmware;
mod flash;
mod guide;
mod log;
mod options;
mod pit;
mod settings;

pub(crate) use device::DevicePanel;
pub(crate) use firmware::FirmwarePanel;
pub(crate) use flash::{step_look, verdict_banner};
pub(crate) use guide::GuidePanel;
pub(crate) use log::LogPanel;

use eframe::egui::Ui;

use crate::gui::{LeftTab, Page, Rustodin};
use crate::widgets::tabs;

impl Rustodin {
    pub(crate) fn left_side(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        tabs(
            ui,
            &mut self.left,
            &[
                (LeftTab::Log, lang.t("gui.tab.log")),
                (LeftTab::Options, lang.t("gui.tab.options")),
                (LeftTab::Pit, "PIT"),
            ],
        );
        ui.add_space(2.0);
        match self.left {
            LeftTab::Log => self.log_tab(ui),
            LeftTab::Options => self.options_tab(ui),
            LeftTab::Pit => self.pit_tab(ui),
        }
    }

    pub(crate) fn right_side(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Flash => self.flash_page(ui),
            Page::Device => self.device_page(ui),
            Page::Firmware => self.firmware_page(ui),
            Page::Guide => self.guide_page(ui),
            Page::Settings => self.settings_page(ui),
        }
    }
}
