use std::path::PathBuf;

use rustodin_core::Lang;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// The color the whole palette of the interface is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Blue,
    Violet,
    Pink,
    Orange,
    Green,
    Teal,
}

impl Accent {
    pub const ALL: [Self; 6] = [
        Self::Blue,
        Self::Violet,
        Self::Pink,
        Self::Orange,
        Self::Green,
        Self::Teal,
    ];

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Blue => "accent.blue",
            Self::Violet => "accent.violet",
            Self::Pink => "accent.pink",
            Self::Orange => "accent.orange",
            Self::Green => "accent.green",
            Self::Teal => "accent.teal",
        }
    }
}

/// User preferences. Unknown fields are ignored and missing ones take their
/// default, so files from other versions keep working.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is an independent checkbox"
)]
pub struct Settings {
    pub language: Option<Lang>,
    pub theme: Theme,
    /// Multiplies the size of the whole interface.
    pub scale: f32,
    pub advanced: bool,
    pub technical_log: bool,
    pub auto_reboot: bool,
    /// Clears the slots after a successful flash.
    pub reset_after: bool,
    pub notifications: bool,
    pub hide_identifiers: bool,
    pub firmware_folder: Option<PathBuf>,
    /// Allows writing to physical devices. Experimental, and off until the
    /// user reads the warning and turns it on.
    pub hardware_flash: bool,
    /// The user read the warning about custom recovery and vbmeta images and
    /// chose not to see it again.
    pub hide_image_warning: bool,
    /// The offer to add an entry to the applications menu was answered.
    pub menu_offered: bool,
    /// Asks a device for its model as soon as it enters Download Mode.
    pub ask_download_mode: bool,
    /// Keeps the logs of the recovery after a sideload.
    pub install_logs: bool,
    /// Shows the simulator and the rehearsal of a flash.
    pub simulator: bool,
    /// The welcome and the tutorial were seen.
    pub welcomed: bool,
    pub accent: Accent,
    pub animations: bool,
    /// Blurs what moves fast, like a camera.
    pub motion_blur: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            theme: Theme::System,
            scale: 1.0,
            advanced: false,
            technical_log: false,
            auto_reboot: true,
            reset_after: false,
            notifications: true,
            hide_identifiers: true,
            firmware_folder: None,
            hardware_flash: false,
            hide_image_warning: false,
            menu_offered: false,
            ask_download_mode: true,
            install_logs: true,
            simulator: false,
            welcomed: false,
            accent: Accent::default(),
            animations: true,
            motion_blur: true,
        }
    }
}

impl Settings {
    #[must_use]
    pub fn lang(&self) -> Lang {
        self.language.unwrap_or_else(Lang::from_environment)
    }

    /// Brings hand-edited values back into range.
    #[must_use]
    pub(crate) fn sane(mut self) -> Self {
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(0.75, 2.0)
        } else {
            1.0
        };
        self
    }
}
