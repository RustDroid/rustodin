//! File dialogs of the system, opened without stopping the window.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use rfd::AsyncFileDialog;
use rustodin_core::Slot;

/// Why a file is being chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    LoadFiles,
    LoadFolder,
    Assign(Slot),
    /// A package for the recovery.
    Package,
    OpenPit,
    SavePit,
    LogText,
    LogJson,
    SupportReport,
    Comparison,
    Compatibility,
    Hash,
    ScanFolder,
    FirmwareFolder,
}

#[derive(Debug, Default)]
pub(crate) struct FileDialogs {
    wanted: Option<Purpose>,
    open: Option<(Purpose, Receiver<Vec<PathBuf>>)>,
}

impl FileDialogs {
    /// Opens the dialog at the end of the frame. One at a time.
    pub(crate) fn ask(&mut self, purpose: Purpose) {
        if self.open.is_none() {
            self.wanted = Some(purpose);
        }
    }

    /// Must run on the main thread, which macOS requires for creating dialogs.
    pub(crate) fn show(
        &mut self,
        ctx: &eframe::egui::Context,
        frame: &eframe::Frame,
        start: Option<&PathBuf>,
    ) {
        let Some(purpose) = self.wanted.take() else {
            return;
        };
        let mut dialog = AsyncFileDialog::new().set_parent(frame);
        if let Some(folder) = start {
            dialog = dialog.set_directory(folder);
        }
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        // The dialogs differ in type, so each one is reduced to a list of paths.
        macro_rules! wait {
            ($future:expr, $paths:expr) => {{
                let future = $future;
                std::thread::spawn(move || {
                    let paths: Vec<PathBuf> =
                        pollster::block_on(future).map($paths).unwrap_or_default();
                    let _ = send.send(paths);
                    ctx.request_repaint();
                })
            }};
        }
        let one = |file: rfd::FileHandle| vec![file.path().to_owned()];
        match purpose {
            Purpose::LoadFiles => {
                wait!(firmware_filter(dialog).pick_files(), |files: Vec<
                    rfd::FileHandle,
                >| {
                    files.iter().map(|f| f.path().to_owned()).collect()
                })
            }
            Purpose::Assign(_) | Purpose::Hash => {
                wait!(firmware_filter(dialog).pick_file(), one)
            }
            Purpose::Package => {
                let dialog = dialog.add_filter("ZIP", &["zip"]);
                wait!(dialog.pick_file(), one)
            }
            Purpose::OpenPit => wait!(dialog.add_filter("PIT", &["pit"]).pick_file(), one),
            Purpose::LoadFolder | Purpose::ScanFolder | Purpose::FirmwareFolder => {
                wait!(dialog.pick_folder(), one)
            }
            Purpose::SavePit => wait!(dialog.set_file_name("device.pit").save_file(), one),
            Purpose::LogText => wait!(dialog.set_file_name("rustodin-log.txt").save_file(), one),
            Purpose::LogJson => wait!(dialog.set_file_name("rustodin-log.json").save_file(), one),
            Purpose::SupportReport => {
                wait!(dialog.set_file_name("rustodin-report.txt").save_file(), one)
            }
            Purpose::Comparison => {
                let name = "rustodin-comparison.txt";
                wait!(dialog.set_file_name(name).save_file(), one)
            }
            Purpose::Compatibility => {
                let name = "rustodin-compatibility.txt";
                wait!(dialog.set_file_name(name).save_file(), one)
            }
        };
        self.open = Some((purpose, receive));
    }

    /// The choice, once there is one. Cancelling gives nothing.
    pub(crate) fn chosen(&mut self) -> Option<(Purpose, Vec<PathBuf>)> {
        let (purpose, receive) = self.open.as_ref()?;
        match receive.try_recv() {
            Ok(paths) => {
                let purpose = *purpose;
                self.open = None;
                (!paths.is_empty()).then_some((purpose, paths))
            }
            Err(TryRecvError::Disconnected) => {
                self.open = None;
                None
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// macOS joins all filters into one list, which would leave no way to see every
/// file, so it gets none.
fn firmware_filter(dialog: AsyncFileDialog) -> AsyncFileDialog {
    if cfg!(target_os = "macos") {
        return dialog;
    }
    dialog
        .add_filter(
            "Firmware",
            &["md5", "tar", "zip", "lz4", "img", "bin", "pit"],
        )
        .add_filter("*", &["*"])
}
