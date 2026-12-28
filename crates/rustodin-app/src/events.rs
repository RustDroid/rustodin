use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rustodin_diagnostics::Diagnosis;
use rustodin_storage::Operation;

use crate::Snapshot;

/// What the application tells whoever is showing it.
#[derive(Debug, Clone)]
pub enum Event {
    /// Something changed. Holds everything needed to draw a screen.
    Changed(Arc<Snapshot>),
    Progress(ProgressUpdate),
    Problem(Diagnosis),
    Finished(OperationReport),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProgressUpdate {
    pub done: u64,
    pub total: u64,
    pub elapsed: Duration,
    /// Partition being written, or file being read.
    pub item: Option<String>,
    /// Position of the item and number of items.
    pub position: Option<(usize, usize)>,
    pub bytes_per_second: Option<f64>,
    pub remaining: Option<Duration>,
    /// Seconds and bytes per second, for the graph. Empty while reading.
    pub samples: Arc<Vec<(f32, f32)>>,
    /// The total is an estimate. Only the recovery knows how much it will read.
    pub approximate: bool,
}

impl ProgressUpdate {
    /// Between 0 and 1, or `None` when the total is unknown.
    #[must_use]
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f64 / self.total as f64).clamp(0.0, 1.0) as f32)
    }
}

/// Choices for one flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlashOptions {
    pub auto_reboot: bool,
    /// The user read the risks and confirmed this very operation. Irrelevant
    /// for the simulator, mandatory for a physical device.
    pub confirmed: bool,
    /// The user read what can go wrong and wants this official firmware even
    /// though it could not be matched to the device. Has no effect on any other
    /// reason to refuse a flash.
    pub accept_unrecognized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Passed,
    Attention,
    Failed,
    /// Can only be known with a real device.
    NeedsHardware,
}

/// One line of the final report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    /// Translation key.
    pub key: String,
    pub args: Vec<(String, String)>,
    pub outcome: StepOutcome,
}

impl StepReport {
    #[must_use]
    pub fn new(key: &str, outcome: StepOutcome) -> Self {
        Self {
            key: key.to_owned(),
            args: Vec::new(),
            outcome,
        }
    }

    #[must_use]
    pub fn arg(mut self, name: &str, value: impl ToString) -> Self {
        self.args.push((name.to_owned(), value.to_string()));
        self
    }

    #[must_use]
    pub fn text(&self, lang: rustodin_core::Lang) -> String {
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        lang.tf(&self.key, &args)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationReport {
    pub operation: Operation,
    /// Nothing failed, as far as the computer can tell.
    pub success: bool,
    /// The result is known. A recovery does not always tell how it went.
    pub confirmed: bool,
    pub steps: Vec<StepReport>,
    pub partitions: Vec<String>,
    pub bytes: u64,
    pub elapsed: Duration,
    pub problem: Option<Diagnosis>,
    /// Folder with the logs of the installation.
    pub logs: Option<PathBuf>,
}
