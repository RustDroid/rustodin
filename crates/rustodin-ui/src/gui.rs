//! The window: its state, its layout and what the messages do to it.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, CentralPanel, Context, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel,
    ViewportCommand,
};
use rustodin_app::{App, Event, OperationReport, ProgressUpdate, Snapshot};
use rustodin_core::{AppState, ConnectionMode, Lang};
use rustodin_diagnostics::{Diagnosis, ErrorCode, Severity, Stage};
use rustodin_firmware::Integrity;
use rustodin_logging::{Level, Module, RecordBuilder};
use rustodin_storage::{HistoryEntry, Operation, Settings};
use rustodin_validator::Verdict;

use crate::desktop::{EntryState, MenuEntry};
use crate::dialogs::Dialog;
use crate::files::{FileDialogs, Purpose};
use crate::screen;
use crate::tasks::{AdbTask, HashTask, notify};
use crate::theme;
use crate::views::{DevicePanel, FirmwarePanel, GuidePanel, LogPanel};
use crate::worker::{Command, Message, Shelved, Worker};

/// What the right side shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Flash,
    Device,
    Firmware,
    Guide,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Log,
    Options,
    Pit,
}

/// The program window.
pub struct Rustodin {
    pub(crate) worker: Worker,
    pub(crate) lang: Lang,
    pub(crate) snapshot: Arc<Snapshot>,
    pub(crate) settings: Settings,
    pub(crate) library: Vec<Shelved>,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) progress: Option<ProgressUpdate>,
    pub(crate) last_report: Option<OperationReport>,
    /// A warning that does not need to interrupt anyone.
    pub(crate) warning: Option<Diagnosis>,
    pub(crate) page: Page,
    pub(crate) left: LeftTab,
    pub(crate) log: LogPanel,
    pub(crate) device: DevicePanel,
    pub(crate) firmware: FirmwarePanel,
    pub(crate) guide: GuidePanel,
    pub(crate) dialogs: Vec<Dialog>,
    pub(crate) files: FileDialogs,
    pub(crate) hash: Option<HashTask>,
    pub(crate) adb_download: Option<AdbTask>,
    /// The `adb` of this computer.
    pub(crate) adb_program: Option<PathBuf>,
    /// Only for the AppImage, which nobody installs.
    pub(crate) menu: Option<(MenuEntry, EntryState)>,
    pub(crate) logo: Option<egui::TextureHandle>,
    worker_stopped: bool,
    /// The window was checked against the size of the screen.
    placed: bool,
}

impl std::fmt::Debug for Rustodin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rustodin")
            .field("page", &self.page)
            .field("state", &self.snapshot.state)
            .finish_non_exhaustive()
    }
}

impl Rustodin {
    /// The window for the current user, with their settings and devices.
    #[must_use]
    pub fn for_user(ctx: &Context) -> Self {
        let mut window = Self::new(ctx, Worker::start(ctx, true, App::for_user));
        window.menu = MenuEntry::for_this_program().map(|entry| {
            let state = entry.state();
            (entry, state)
        });
        match &window.menu {
            Some((entry, EntryState::Ours)) => {
                if let Err(error) = entry.follow() {
                    window.menu_failed(&error);
                }
            }
            Some((_, EntryState::Missing)) if !window.settings.menu_offered => {
                window.offer_menu_entry();
            }
            _ => {}
        }
        window
    }

    /// Adds the AppImage to the applications menu, or removes it.
    pub(crate) fn change_menu(&mut self, add: bool) {
        let Some((entry, state)) = &mut self.menu else {
            return;
        };
        let result = if add { entry.add() } else { entry.remove() };
        *state = entry.state();
        if let Err(error) = result {
            self.menu_failed(&error);
        }
    }

    fn menu_failed(&mut self, error: &std::io::Error) {
        self.problem(Diagnosis::new(
            ErrorCode::IoWrite,
            Stage::Settings,
            error.to_string(),
        ));
    }

    /// Looks for `adb` again.
    fn find_adb(&mut self) {
        self.adb_program = rustodin_adb::find_program(&self.worker.paths.platform_tools());
    }

    fn adb_finished(&mut self, result: Result<PathBuf, rustodin_adb::AdbError>) {
        let version = self.adb_download.take().map(|t| t.release.version);
        match result {
            Ok(_) => {
                self.worker.log.write(
                    RecordBuilder::new(Level::Success, Module::Adb, "log.adb_downloaded")
                        .arg("version", version.unwrap_or_default()),
                );
                self.find_adb();
                self.send(Command::StartAdb);
            }
            // The user knows, since they pressed the button.
            Err(rustodin_adb::AdbError::Cancelled) => {}
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Tools)),
        }
    }

    #[must_use]
    pub fn new(ctx: &Context, worker: Worker) -> Self {
        theme::install(ctx);
        let settings = worker.settings.clone();
        theme::select(ctx, settings.theme, settings.scale);
        let logo = eframe::icon_data::from_png_bytes(crate::ICON)
            .ok()
            .map(|icon| {
                let size = [icon.width as usize, icon.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
            });
        let mut window = Self {
            worker,
            lang: settings.lang(),
            snapshot: Arc::default(),
            settings,
            library: Vec::new(),
            history: Vec::new(),
            progress: None,
            last_report: None,
            warning: None,
            page: Page::Flash,
            left: LeftTab::Log,
            log: LogPanel::default(),
            device: DevicePanel::default(),
            firmware: FirmwarePanel::default(),
            guide: GuidePanel::default(),
            dialogs: Vec::new(),
            files: FileDialogs::default(),
            hash: None,
            adb_download: None,
            adb_program: None,
            menu: None,
            logo,
            worker_stopped: false,
            placed: false,
        };
        window.find_adb();
        window
    }

    #[must_use]
    pub fn state(&self) -> AppState {
        self.snapshot.state
    }

    /// How much of the current operation is done, from 0 to 1.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        let running = self.progress.as_ref().and_then(|p| p.fraction());
        running.unwrap_or(match self.state() {
            AppState::Completed => 1.0,
            _ => 0.0,
        })
    }

    #[must_use]
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn open_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn open_left(&mut self, tab: LeftTab) {
        self.left = tab;
    }

    /// Opens a guide by name.
    pub fn open_guide(&mut self, slug: &str) {
        self.guide.open(slug);
        self.page = Page::Guide;
    }

    /// Closes every open dialog, as if the user had dismissed them.
    pub fn dismiss_dialogs(&mut self) {
        self.dialogs.clear();
    }

    /// Asks before anything is downloaded.
    pub fn offer_adb(&mut self) {
        self.dialogs.push(Dialog::DownloadAdb);
    }

    pub fn offer_menu_entry(&mut self) {
        self.dialogs.push(Dialog::OfferMenu);
    }

    pub fn change_settings(&mut self, ctx: &Context, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.lang = self.settings.lang();
        theme::select(ctx, self.settings.theme, self.settings.scale);
        self.send(Command::Settings(Box::new(self.settings.clone())));
    }

    /// Sends a command to the application thread.
    pub fn send(&mut self, command: Command) {
        if !self.worker.send(command) {
            self.worker_gone();
        }
    }

    fn worker_gone(&mut self) {
        if !self.worker_stopped {
            self.worker_stopped = true;
            let text = "the application thread stopped";
            self.dialogs.push(Dialog::Problem(Diagnosis::new(
                ErrorCode::SysInternal,
                Stage::Startup,
                text,
            )));
        }
    }

    /// Work in progress that can be stopped without consequences.
    pub(crate) fn can_cancel(&self) -> bool {
        self.state().is_busy() && !self.state().is_critical()
    }

    fn receive(&mut self, ctx: &Context) {
        loop {
            match self.worker.receive() {
                Ok(None) => return,
                Ok(Some(message)) => self.handle(ctx, message),
                Err(()) => return self.worker_gone(),
            }
        }
    }

    fn handle(&mut self, ctx: &Context, message: Message) {
        match message {
            Message::App(Event::Changed(snapshot)) => {
                // Progress belongs to one state. Only the end of a flash keeps
                // it, so that the bar does not go back to zero for a moment.
                let same = snapshot.state == self.snapshot.state;
                if !same && snapshot.state != AppState::Verifying {
                    self.progress = None;
                }
                self.snapshot = snapshot;
            }
            Message::App(Event::Progress(update)) => self.progress = Some(update),
            Message::App(Event::Problem(diagnosis)) => self.problem(diagnosis),
            Message::App(Event::Finished(report)) => self.finished(ctx, report),
            Message::Library(library) => self.library = library,
            Message::History(history) => self.history = history,
            Message::Connection(found) => self.device.connection = Some(found),
            Message::ModelRefused => self.device.model_refused = true,
            Message::Report(text) => self.dialogs.push(Dialog::Report(text)),
        }
    }

    pub(crate) fn problem(&mut self, diagnosis: Diagnosis) {
        if diagnosis.code == ErrorCode::DevOtherBrand {
            // Shown at the top and on the pages for as long as it is true.
            return;
        }
        if diagnosis.code.severity() == Severity::Warning {
            self.warning = Some(diagnosis);
            return;
        }
        let shown = self
            .dialogs
            .iter()
            .any(|d| matches!(d, Dialog::Problem(p) if p.code == diagnosis.code));
        if !shown {
            self.dialogs.push(Dialog::Problem(diagnosis));
        }
    }

    fn finished(&mut self, ctx: &Context, report: OperationReport) {
        // The result dialog already shows the problem.
        if let Some(problem) = &report.problem {
            self.dialogs
                .retain(|d| !matches!(d, Dialog::Problem(p) if p.code == problem.code));
        }
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if self.settings.notifications && !focused {
            let result = if report.success { "PASS" } else { "FAIL" };
            notify(
                format!("Rustodin: {result}"),
                self.lang.t(report.operation.key()).to_owned(),
            );
        }
        self.dialogs.push(Dialog::Finished(report.clone()));
        self.last_report = Some(report);
    }

    fn file_chosen(&mut self, ctx: &Context, purpose: Purpose, mut paths: Vec<PathBuf>) {
        if matches!(purpose, Purpose::LoadFiles | Purpose::LoadFolder) {
            return self.send(Command::Load(paths));
        }
        let Some(path) = paths.pop() else { return };
        match purpose {
            Purpose::LoadFiles | Purpose::LoadFolder => {}
            Purpose::Assign(slot) => self.send(Command::Assign(slot, path)),
            Purpose::OpenPit => self.send(Command::Load(vec![path])),
            Purpose::SavePit => self.send(Command::SavePit(path)),
            Purpose::SupportReport => self.send(Command::SaveReport(path)),
            Purpose::Comparison => self.send(Command::SaveComparison(path)),
            Purpose::Compatibility => self.send(Command::SaveCompatibility(path)),
            Purpose::ScanFolder => self.send(Command::ScanFolder(path)),
            Purpose::FirmwareFolder => {
                self.change_settings(ctx, |s| s.firmware_folder = Some(path))
            }
            Purpose::Hash => self.hash = Some(HashTask::start(ctx, &path)),
            Purpose::LogText | Purpose::LogJson => {
                self.export_log(&path, purpose == Purpose::LogJson)
            }
        }
    }

    fn shortcuts(&mut self, ctx: &Context) {
        let pressed = |modifiers, key| {
            ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)))
        };
        let command = Modifiers::COMMAND;
        for (key, page) in [
            (Key::Num1, Page::Flash),
            (Key::Num2, Page::Device),
            (Key::Num3, Page::Firmware),
            (Key::Num4, Page::Guide),
            (Key::Num5, Page::Settings),
        ] {
            if pressed(command, key) {
                self.page = page;
            }
        }
        if pressed(Modifiers::NONE, Key::F1) {
            self.page = Page::Guide;
        }
        if pressed(command, Key::F) {
            if self.page == Page::Guide {
                self.guide.focus_search();
            } else {
                self.left = LeftTab::Log;
                self.log.focus_search();
            }
        }
        // Everything below starts something, so it waits for open dialogs.
        if !self.dialogs.is_empty() || self.state().is_busy() {
            return;
        }
        if pressed(command | Modifiers::SHIFT, Key::O) {
            self.files.ask(Purpose::LoadFolder);
        }
        if pressed(command, Key::O) {
            self.files.ask(Purpose::LoadFiles);
        }
        if pressed(Modifiers::NONE, Key::F5) {
            self.send(Command::Refresh);
        }
        let loaded = !self.snapshot.firmware.is_empty();
        if pressed(Modifiers::NONE, Key::F6) && loaded {
            self.send(Command::Analyze);
        }
        if pressed(Modifiers::NONE, Key::F7) && loaded {
            self.send(Command::DryRun);
        }
        if pressed(command, Key::Enter) && self.start_blocker().is_none() {
            self.ask_to_start();
        }
    }

    /// Why an official firmware that was not recognized cannot be accepted.
    pub(crate) fn accept_blocker(&self) -> Option<ErrorCode> {
        let unrecognized = self
            .snapshot
            .report
            .as_ref()
            .is_some_and(|r| r.unrecognized);
        if !unrecognized {
            return Some(ErrorCode::SecBlocked);
        }
        self.snapshot
            .flash_blocker(self.settings.hardware_flash)
            .filter(|code| *code != ErrorCode::SecBlocked)
    }

    /// Why Start is disabled.
    pub(crate) fn start_blocker(&self) -> Option<ErrorCode> {
        let snapshot = &self.snapshot;
        snapshot
            .flash_blocker(self.settings.hardware_flash)
            .or_else(|| {
                // A physical device also needs an analysis with a good enough answer.
                let allowed = snapshot
                    .report
                    .as_ref()
                    .is_some_and(|r| r.verdict.allows_flash());
                (snapshot.simulator.is_none() && !allowed).then_some(ErrorCode::SecBlocked)
            })
    }

    /// Opens the summary the user must confirm. Nothing is written before that.
    pub(crate) fn ask_to_start(&mut self) {
        if self.snapshot.firmware.is_custom_image() && !self.settings.hide_image_warning {
            self.dialogs.push(Dialog::CustomImage { hide: false });
        } else {
            self.confirm(false);
        }
    }

    /// `accept` goes on with an official firmware that was not recognized.
    pub(crate) fn confirm(&mut self, accept: bool) {
        self.dialogs.push(Dialog::Confirm {
            understood: false,
            typed: String::new(),
            accept,
        });
    }

    /// What to do next, for people who are new to this.
    pub(crate) fn next_step(&self) -> Option<&'static str> {
        let snapshot = &self.snapshot;
        if self.state().is_busy() {
            return None;
        }
        if snapshot.firmware.is_empty() {
            return Some("gui.hint.load");
        }
        let checked = snapshot
            .firmware
            .packages()
            .all(|(_, p)| p.integrity != Integrity::NotChecked);
        if !checked {
            return Some("gui.hint.analyze");
        }
        if let Some(report) = &snapshot.report
            && report.verdict == Verdict::Incompatible
        {
            return Some(if report.unrecognized {
                "gui.hint.unrecognized"
            } else {
                "gui.hint.blocked"
            });
        }
        let download = snapshot
            .device
            .as_ref()
            .is_some_and(|d| d.mode == ConnectionMode::Download);
        if !download {
            return Some("gui.hint.download");
        }
        if !snapshot.rehearsed {
            return Some("gui.hint.simulate");
        }
        Some("gui.hint.start")
    }

    fn close_requested(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.state().is_critical() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self
                .dialogs
                .iter()
                .any(|d| matches!(d, Dialog::CannotClose))
            {
                self.dialogs.push(Dialog::CannotClose);
            }
        }
    }

    fn dropped_files(&mut self, ctx: &Context) {
        let paths: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect()
        });
        if !paths.is_empty() && !self.state().is_busy() {
            // Loading only identifies the files. The user decides what happens next.
            self.page = Page::Flash;
            self.send(Command::Load(paths));
        }
    }

    /// The operation being shown is a simulation or a rehearsal.
    pub(crate) fn is_simulated(&self) -> bool {
        self.snapshot.simulator.is_some()
            || self
                .last_report
                .as_ref()
                .is_some_and(|r| r.operation != Operation::Flash)
    }
}

impl eframe::App for Rustodin {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if cfg!(windows) && !self.placed {
            self.placed = screen::fit_window(ctx);
        }
        self.receive(ctx);
        self.close_requested(ctx);
        if !self.state().is_critical() {
            self.dialogs.retain(|d| !matches!(d, Dialog::CannotClose));
        }
        if let Some((purpose, paths)) = self.files.chosen() {
            self.file_chosen(ctx, purpose, paths);
        }
        if let Some(diagnosis) = self.hash.as_mut().and_then(HashTask::poll) {
            self.hash = None;
            self.problem(diagnosis);
        }
        if let Some(result) = self.adb_download.as_ref().and_then(AdbTask::poll) {
            self.adb_finished(result);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        self.dropped_files(&ctx);

        let bar = Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(Margin::symmetric(10, 7));
        Panel::top("status")
            .frame(bar)
            .resizable(false)
            .show(ui, |ui| self.status_strip(ui));
        Panel::bottom("actions")
            .frame(bar)
            .resizable(false)
            .show(ui, |ui| self.action_bar(ui));
        Panel::bottom("navigation")
            .frame(bar)
            .resizable(false)
            .show(ui, |ui| self.navigation(ui));
        let width = ui.available_width();
        Panel::left("left")
            .frame(bar)
            .resizable(true)
            .default_size(width * 0.42)
            .size_range(300.0..=(width - 420.0).max(320.0))
            .show(ui, |ui| self.left_side(ui));
        CentralPanel::default()
            .frame(bar)
            .show(ui, |ui| self.right_side(ui));

        self.drop_target(&ctx);
        self.show_dialogs(&ctx);
        self.files
            .show(&ctx, frame, self.settings.firmware_folder.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use rustodin_logging::LogHub;
    use rustodin_storage::{Paths, Storage};

    use super::*;

    #[test]
    fn a_flash_does_not_begin_with_the_progress_of_the_preparation() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().expect("a temporary folder");
        let storage = Storage::new(Paths::at(dir.path().join("data")));
        let worker = Worker::start(&ctx, false, |sink| {
            App::new(storage, LogHub::default(), sink)
        });
        let mut gui = Rustodin::new(&ctx, worker);
        let mut fraction = |state, done| {
            let snapshot = Snapshot {
                state,
                ..Snapshot::default()
            };
            gui.handle(&ctx, Message::App(Event::Changed(Arc::new(snapshot))));
            let before = gui.fraction();
            let update = ProgressUpdate {
                done,
                total: 100,
                ..ProgressUpdate::default()
            };
            gui.handle(&ctx, Message::App(Event::Progress(update)));
            before
        };
        assert_eq!(fraction(AppState::Preparing, 90), 0.0);
        assert_eq!(fraction(AppState::Flashing, 50), 0.0);
        assert_eq!(fraction(AppState::Flashing, 100), 0.5);
        assert_eq!(fraction(AppState::Verifying, 100), 1.0);
        assert_eq!(fraction(AppState::Completed, 0), 1.0);
    }
}
