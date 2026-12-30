use std::time::Duration;

use chrono::{DateTime, Local};
use rustodin_core::{Lang, format};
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

impl OperationResult {
    /// The word that Odin users look for.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Success => "PASS",
            Self::Unconfirmed => "SENT",
            Self::Failure => "FAIL",
        }
    }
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
    /// The user took the responsibility for something that the analysis had
    /// refused, such as a firmware that could not be matched to the device.
    #[serde(default)]
    pub unrecognized: bool,
}

impl HistoryEntry {
    /// A few lines for the support report.
    #[must_use]
    pub fn describe(&self, lang: Lang) -> String {
        let mut line = vec![
            self.at.format("%Y-%m-%d %H:%M").to_string(),
            format!("{} {}", self.result.word(), lang.t(self.operation.key())),
            self.model.clone().unwrap_or_else(|| "?".to_owned()),
            lang.bytes(self.bytes),
            format::clock(Duration::from_secs(self.seconds)),
        ];
        line.extend(self.code.map(|code| code.to_string()));
        let files = self.files.iter();
        let files = files.map(|(slot, name)| format!("\n{slot}: {name}"));
        line.join(" · ") + &files.collect::<String>()
    }
}
