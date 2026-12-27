//! Long work that does not involve the device, on its own thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use rustodin_diagnostics::{Diagnosis, Stage};
use rustodin_firmware::hash::{Hashes, hash_file};
use rustodin_firmware::{FirmwareError, Job};

/// Calculates the checksums of one file.
#[derive(Debug)]
pub(crate) struct HashTask {
    pub(crate) path: PathBuf,
    pub(crate) result: Option<Hashes>,
    progress: Arc<(AtomicU64, AtomicU64)>,
    cancel: Arc<AtomicBool>,
    receive: Receiver<Result<Hashes, FirmwareError>>,
}

impl HashTask {
    pub(crate) fn start(ctx: &egui::Context, path: &Path) -> Self {
        let progress = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
        let cancel = Arc::new(AtomicBool::new(false));
        let (send, receive) = mpsc::channel();
        let (file, shared, stop, ctx) = (
            path.to_owned(),
            Arc::clone(&progress),
            Arc::clone(&cancel),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            let report = |done: u64, total: u64| {
                shared.0.store(done, Ordering::Relaxed);
                shared.1.store(total, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let _ = send.send(hash_file(&file, Job::new(&report, &stop)));
            ctx.request_repaint();
        });
        Self {
            path: path.to_owned(),
            result: None,
            progress,
            cancel,
            receive,
        }
    }

    /// Picks up the result. An error is returned once.
    pub(crate) fn poll(&mut self) -> Option<Diagnosis> {
        match self.receive.try_recv() {
            Ok(Ok(hashes)) => {
                self.result = Some(hashes);
                None
            }
            Ok(Err(error)) => Some(Diagnosis::of(&error, Stage::Tools)),
            Err(_) => None,
        }
    }

    pub(crate) fn fraction(&self) -> f32 {
        let total = self.progress.1.load(Ordering::Relaxed).max(1);
        (self.progress.0.load(Ordering::Relaxed) as f64 / total as f64) as f32
    }
}

impl Drop for HashTask {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Shows a notification of the system. Failing to do so is not a problem worth
/// reporting: the window shows the same result.
pub(crate) fn notify(summary: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .appname("Rustodin")
            .summary(&summary)
            .body(&body)
            .show();
    });
}
