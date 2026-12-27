//! Firmware slots, as Odin users know them.

use std::fmt;

use serde::{Deserialize, Serialize};

/// One of the five rows of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Slot {
    Bl,
    Ap,
    Cp,
    Csc,
    UserData,
}

impl Slot {
    /// Also the order in which images are sent.
    pub const ALL: [Self; 5] = [Self::Bl, Self::Ap, Self::Cp, Self::Csc, Self::UserData];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bl => "BL",
            Self::Ap => "AP",
            Self::Cp => "CP",
            Self::Csc => "CSC",
            Self::UserData => "USERDATA",
        }
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What a file turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FirmwareKind {
    Bl,
    Ap,
    Cp,
    Csc,
    HomeCsc,
    UserData,
    Pit,
    Recovery,
    /// Only the table that Verified Boot checks the other partitions against.
    Vbmeta,
    /// A partition image on its own, outside any package.
    Image,
    Unknown,
}

impl FirmwareKind {
    #[must_use]
    pub const fn slot(self) -> Option<Slot> {
        match self {
            Self::Bl => Some(Slot::Bl),
            // Odin loads packages with a single partition through AP.
            Self::Ap | Self::Recovery | Self::Vbmeta => Some(Slot::Ap),
            Self::Cp => Some(Slot::Cp),
            Self::Csc | Self::HomeCsc => Some(Slot::Csc),
            Self::UserData => Some(Slot::UserData),
            Self::Pit | Self::Image | Self::Unknown => None,
        }
    }

    /// A single partition that people usually replace with one that did not
    /// come from Samsung.
    #[must_use]
    pub const fn is_single_partition(self) -> bool {
        matches!(self, Self::Recovery | Self::Vbmeta)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bl => "BL",
            Self::Ap => "AP",
            Self::Cp => "CP",
            Self::Csc => "CSC",
            Self::HomeCsc => "HOME_CSC",
            Self::UserData => "USERDATA",
            Self::Pit => "PIT",
            Self::Recovery => "RECOVERY",
            Self::Vbmeta => "VBMETA",
            Self::Image => "IMAGE",
            Self::Unknown => "?",
        }
    }
}

impl fmt::Display for FirmwareKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}
