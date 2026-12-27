//! Progress and cancellation for long reads.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::FirmwareError;

/// Passed to anything that may take more than a moment.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    report: &'a (dyn Fn(u64, u64) + Sync),
    cancel: &'a AtomicBool,
}

static NEVER: AtomicBool = AtomicBool::new(false);

impl fmt::Debug for Job<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("cancel", &self.cancel)
            .finish_non_exhaustive()
    }
}

impl<'a> Job<'a> {
    /// `report` receives the bytes done so far and the total.
    pub const fn new(report: &'a (dyn Fn(u64, u64) + Sync), cancel: &'a AtomicBool) -> Self {
        Self { report, cancel }
    }

    /// Runs to the end without reporting.
    #[must_use]
    pub fn quiet() -> Job<'static> {
        Job {
            report: &|_, _| {},
            cancel: &NEVER,
        }
    }

    #[must_use]
    pub const fn cancel_flag(&self) -> &'a AtomicBool {
        self.cancel
    }

    #[must_use]
    pub const fn reporter(&self) -> &'a (dyn Fn(u64, u64) + Sync) {
        self.report
    }

    pub fn step(&self, done: u64, total: u64) -> Result<(), FirmwareError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(FirmwareError::Cancelled);
        }
        (self.report)(done, total);
        Ok(())
    }
}
