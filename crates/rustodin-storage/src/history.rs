use chrono::{DateTime, Local};
use rustodin_diagnostics::ErrorCode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Flash,
    DryRun,
    SimulatedFlash,
    Sideload,
}

impl Operation {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Flash => "operation.flash",
            Self::DryRun => "operation.dry_run",
            Self::SimulatedFlash => "operation.simulated_flash",
            Self::Sideload => "operation.sideload",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationResult {
    Success,
    /// The work is done, but nobody said how it went.
    Unconfirmed,
    Failure,
}

/// One finished operation. It never holds a serial number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at: DateTime<Local>,
    pub operation: Operation,
    pub result: OperationResult,
    pub model: Option<String>,
    pub firmware: Option<String>,
    /// Slot label and file name.
    pub files: Vec<(String, String)>,
    pub bytes: u64,
    pub seconds: u64,
    pub code: Option<ErrorCode>,
    /// The user took the responsibility for a firmware that could not be
    /// matched to the device.
    #[serde(default)]
    pub unrecognized: bool,
}
