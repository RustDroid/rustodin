//! The window: its state, its layout and what the messages do to it.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, CentralPanel, Context, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel,
    ViewportCommand, vec2,
};
use rustodin_app::{App, Doubtful, Event, OperationReport, ProgressUpdate, Snapshot};
use rustodin_core::{AppState, ConnectionMode, Lang};
use rustodin_diagnostics::{Diagnosis, ErrorCode, Severity, Stage};
use rustodin_firmware::Integrity;
use rustodin_logging::{Level, Module, RecordBuilder};
use rustodin_storage::{Accent, HistoryEntry, Operation, Settings};
use rustodin_validator::{Exception, Verdict};

use crate::desktop::{EntryState, MenuEntry};
use crate::dialogs::{Afterwards, Dialog};
use crate::files::{FileDialogs, Purpose};
use crate::motion::{self, Crossfade, Curtain, Scene};
use crate::screen;
use crate::tasks::{AdbTask, HashTask, notify};
use crate::theme::{self, colors};
use crate::views::{DevicePanel, FirmwarePanel, GuidePanel, LogPanel};
use crate::worker::{Command, Message, Shelved, Worker};

/// What the middle of the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Flash,
    Sideload,
    Device,
    Firmware,
    Guide,
    Settings,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Flash,
        Self::Sideload,
        Self::Device,
        Self::Firmware,
        Self::Guide,
        Self::Settings,
    ];

    /// The other pages need all the width.
    const fn has_side(self) -> bool {
        matches!(self, Self::Flash | Self::Sideload | Self::Device)
    }
}

/// What the panel next to the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideTab {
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
    /// What was started last.
    pub(crate) started: Operation,
    /// A package the user just chose, to be confirmed as soon as it is read.
    pub(crate) chosen_package: Option<PathBuf>,
    /// The step of the tutorial, while it is open.
    pub(crate) tour: Option<usize>,
    /// A warning that does not need to interrupt anyone.
    pub(crate) warning: Option<Diagnosis>,
    pub(crate) page: Page,
    pub(crate) side: SideTab,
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
    /// The pages, and what changes together with them.
    pub(crate) pages: Scene,
    pub(crate) side_tabs: Scene,
    pub(crate) tour_steps: Scene,
    /// Seconds since the welcome was opened.
    pub(crate) tour_time: f32,
    pub(crate) curtain: Curtain<std::mem::Discriminant<Dialog>>,
    look: Crossfade<(Accent, bool)>,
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
            // The first time, it comes after the welcome.
            Some((_, EntryState::Missing)) if window.tour.is_none() => {
                window.offer_menu_once();
            }
            _ => {}
        }
        window
    }

    /// Only the AppImage has something to offer, and only once.
    pub(crate) fn offer_menu_once(&mut self) {
        let missing = matches!(self.menu, Some((_, EntryState::Missing)));
        if missing && !self.settings.menu_offered {
            self.offer_menu_entry();
        }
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
        theme::select(ctx, &settings);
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
            tour: (!settings.welcomed).then_some(0),
            settings,
            library: Vec::new(),
            history: Vec::new(),
            progress: None,
            last_report: None,
            started: Operation::Flash,
            chosen_package: None,
            warning: None,
            page: Page::Flash,
            side: SideTab::Log,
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
            pages: Scene::default(),
            side_tabs: Scene::default(),
            tour_steps: Scene::default(),
            tour_time: 0.0,
            curtain: Curtain::default(),
            look: Crossfade::default(),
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

    pub fn open_side(&mut self, tab: SideTab) {
        self.side = tab;
    }

    /// Shows the welcome and the tutorial, from the beginning.
    pub fn open_tour(&mut self) {
        self.tour = Some(0);
        self.tour_time = 0.0;
        self.tour_steps = Scene::default();
    }

    /// Looks at a package and, if it can be installed, asks for the one
    /// confirmation that the installation needs.
    pub fn choose_package(&mut self, path: PathBuf) {
        self.page = Page::Sideload;
        self.chosen_package = Some(path.clone());
        self.send(Command::ChoosePackage(path));
    }

    /// Opens the summary the user must confirm. Nothing is sent before that.
    pub(crate) fn ask_to_install(&mut self) {
        if self.snapshot.sideload_blocker().is_none() {
            self.dialogs.push(Dialog::Install { checked: false });
        }
    }

    pub(crate) fn open_folder(&mut self, folder: &std::path::Path) {
        if let Err(error) = crate::desktop::open_folder(folder) {
            self.problem(Diagnosis::new(
                ErrorCode::IoRead,
                Stage::Tools,
                error.to_string(),
            ));
        }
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
        theme::select(ctx, &self.settings);
        self.send(Command::Settings(Box::new(self.settings.clone())));
    }

    /// Sends a command to the application thread.
    pub fn send(&mut self, command: Command) {
        let started = match &command {
            Command::DryRun => Some(Operation::DryRun),
            Command::Flash(_) if self.snapshot.simulator.is_some() => {
                Some(Operation::SimulatedFlash)
            }
            Command::Flash(_) => Some(Operation::Flash),
            Command::Sideload => Some(Operation::Sideload),
            _ => None,
        };
        if let Some(operation) = started {
            self.started = operation;
            self.last_report = None;
            self.progress = None;
        }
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
                // Progress belongs to one state. The end of a flash keeps it, so
                // that the bar does not go back to zero for a moment, and so does
                // an interrupted one, which stopped somewhere.
                let goes_on = matches!(
                    snapshot.state,
                    AppState::Verifying | AppState::RecoveryRequired
                );
                if snapshot.state != self.snapshot.state && !goes_on {
                    self.progress = None;
                }
                self.ask_about(snapshot.doubtful.as_ref());
                self.snapshot = snapshot;
                self.package_read();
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

    /// Asks once about files that wait for an answer.
    fn ask_about(&mut self, doubtful: Option<&Arc<Doubtful>>) {
        let before = self.snapshot.doubtful.as_ref();
        if doubtful.map(Arc::as_ptr) == before.map(Arc::as_ptr) {
            return;
        }
        self.dialogs.retain(|d| !matches!(d, Dialog::Doubtful(_)));
        if let Some(doubtful) = doubtful {
            self.dialogs.push(Dialog::Doubtful(Arc::clone(doubtful)));
        }
    }

    /// The package that was just chosen is known now.
    fn package_read(&mut self) {
        let read = self.snapshot.sideload.as_ref().map(|p| &p.path);
        if self.chosen_package.is_some() && self.chosen_package.as_ref() == read {
            self.chosen_package = None;
            self.ask_to_install();
        }
    }

    pub(crate) fn problem(&mut self, diagnosis: Diagnosis) {
        self.chosen_package = None;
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
            let result = result_word(&report);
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
            Purpose::Package => self.choose_package(path),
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
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
        ];
        for (key, page) in keys.into_iter().zip(Page::ALL) {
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
                if !self.page.has_side() {
                    self.page = Page::Flash;
                }
                self.side = SideTab::Log;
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
        if pressed(Modifiers::NONE, Key::F7) && loaded && self.settings.simulator {
            self.send(Command::DryRun);
        }
        if pressed(command, Key::Enter) {
            if self.page == Page::Sideload {
                self.ask_to_install();
            } else {
                self.ask_to_start();
            }
        }
    }

    /// What the user may go on with, in spite of the analysis.
    pub(crate) fn exception(&self) -> Option<Exception> {
        self.snapshot.report.as_ref()?.exception
    }

    /// Why the user cannot go on in spite of the analysis.
    pub(crate) fn accept_blocker(&self) -> Option<ErrorCode> {
        if self.exception().is_none() {
            return Some(ErrorCode::SecBlocked);
        }
        self.snapshot
            .flash_blocker(true)
            .filter(|code| *code != ErrorCode::SecBlocked)
            .or_else(|| self.not_allowed())
    }

    /// Why a flash cannot start. The missing permission comes last, because
    /// the button of the flash offers to give it.
    pub(crate) fn start_blocker(&self) -> Option<ErrorCode> {
        let snapshot = &self.snapshot;
        snapshot
            .flash_blocker(true)
            .or_else(|| {
                // A physical device also needs an analysis with a good enough answer.
                let allowed = snapshot
                    .report
                    .as_ref()
                    .is_some_and(|r| r.verdict.allows_flash());
                (snapshot.simulator.is_none() && !allowed).then_some(ErrorCode::SecBlocked)
            })
            .or_else(|| self.not_allowed())
    }

    /// Writing to physical devices is off until the user turns it on.
    fn not_allowed(&self) -> Option<ErrorCode> {
        let missing = self.snapshot.simulator.is_none() && !self.settings.hardware_flash;
        missing.then_some(ErrorCode::SecNotAuthorized)
    }

    /// Opens the summary the user must confirm. Nothing is written before that.
    pub(crate) fn ask_to_start(&mut self) {
        match self.start_blocker() {
            None => {}
            Some(ErrorCode::SecNotAuthorized) => {
                return self.dialogs.push(Dialog::AllowHardware {
                    understood: false,
                    then: Afterwards::Start,
                });
            }
            Some(_) => return,
        }
        // The part about a locked bootloader is always worth reading.
        let warn = !self.settings.hide_image_warning || self.snapshot.says_locked();
        if self.snapshot.firmware.has_custom_image() && warn {
            self.dialogs.push(Dialog::CustomImage { hide: false });
        } else {
            self.confirm(false, String::new());
        }
    }

    /// Opens the questions about going on in spite of the analysis.
    pub(crate) fn ask_to_accept(&mut self) {
        let Some(exception) = self.exception() else {
            return;
        };
        match self.accept_blocker() {
            None => self.dialogs.push(Dialog::TakeRisk {
                exception,
                ticks: [false; 3],
                typed: String::new(),
            }),
            Some(ErrorCode::SecNotAuthorized) => self.dialogs.push(Dialog::AllowHardware {
                understood: false,
                then: Afterwards::Accept,
            }),
            Some(_) => {}
        }
    }

    /// `accept` goes on in spite of the analysis. `typed` is the model, when the
    /// user has just typed it.
    pub(crate) fn confirm(&mut self, accept: bool, typed: String) {
        self.dialogs.push(Dialog::Confirm {
            understood: false,
            typed,
            accept,
        });
    }

    /// What to do next, for people who are new to this.
    pub(crate) fn next_step(&self) -> Option<&'static str> {
        let snapshot = &self.snapshot;
        if self.state().is_busy() {
            return None;
        }
        if snapshot.session_used {
            return Some("gui.hint.session_used");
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
            return Some(match report.exception {
                Some(Exception::UnrecognizedFirmware) => "gui.hint.unrecognized",
                Some(Exception::CustomImage) => "gui.hint.false_positive",
                None => "gui.hint.blocked",
            });
        }
        let download = snapshot
            .device
            .as_ref()
            .is_some_and(|d| d.mode == ConnectionMode::Download);
        if !download {
            return Some("gui.hint.download");
        }
        // A device that came back has to be compared again before Start works.
        if self.start_blocker() == Some(ErrorCode::SecBlocked) {
            return Some("gui.hint.analyze");
        }
        if !snapshot.rehearsed && self.settings.simulator {
            return Some("gui.hint.simulate");
        }
        if self.start_blocker() == Some(ErrorCode::SecNotAuthorized) {
            return Some("gui.hint.allow");
        }
        Some("gui.hint.start")
    }

    fn close_requested(&mut self, ctx: &Context) {
        let writing = self.state().is_critical() && !self.worker_stopped;
        if ctx.input(|i| i.viewport().close_requested()) && writing {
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
        if paths.is_empty() || self.state().is_busy() || !self.dialogs.is_empty() {
            return;
        }
        if self.page == Page::Sideload
            && let [path] = paths.as_slice()
        {
            self.choose_package(path.clone());
        } else {
            // Loading only identifies the files. The user decides what happens next.
            self.page = Page::Flash;
            self.send(Command::Load(paths));
        }
    }
}

impl Rustodin {
    /// Navigation on the left, the state on the top, what can be done on the
    /// bottom, and the log next to the page.
    fn layout(&mut self, ui: &mut egui::Ui) {
        let plain = |x, y| {
            Frame::new()
                .fill(ui.visuals().panel_fill)
                .inner_margin(Margin::symmetric(x, y))
        };
        let (rail, bar) = (plain(6, 10), plain(12, 8));
        Panel::left("rail")
            .frame(rail)
            .resizable(false)
            .show_separator_line(false)
            .exact_size(92.0)
            .show(ui, |ui| self.navigation(ui));
        // A click in what comes next counts from the next frame on.
        let page = self.page as usize;
        self.pages.begin(ui.ctx(), page, vec2(0.0, 1.0));
        Panel::top("status")
            .frame(bar)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| self.status_bar(ui));
        if matches!(self.page, Page::Flash | Page::Sideload) {
            Panel::bottom("actions")
                .frame(bar)
                .resizable(false)
                .show_separator_line(false)
                .show(ui, |ui| {
                    let from = motion::mark(ui);
                    self.action_bar(ui);
                    let area = ui.clip_rect();
                    self.pages.drew(ui, part::ACTIONS, page, area, from);
                });
        }
        if self.page.has_side() {
            let width = ui.available_width();
            Panel::right("side")
                .frame(bar)
                .resizable(true)
                .show_separator_line(false)
                .default_size(width * 0.4)
                .size_range(290.0..=(width - 430.0).max(310.0))
                .show(ui, |ui| {
                    let from = motion::mark(ui);
                    self.side_panel(ui);
                    // The same on every page that has it.
                    let area = ui.clip_rect();
                    self.pages.drew(ui, part::SIDE, 0, area, from);
                });
        }
        CentralPanel::default().frame(bar).show(ui, |ui| {
            let from = motion::mark(ui);
            self.page_view(ui);
            let area = ui.clip_rect();
            self.pages.drew(ui, part::PAGE, page, area, from);
        });
        self.pages.finish(ui, colors(ui).page());
    }
}

/// What changes with the page.
pub(crate) mod part {
    pub(crate) const TITLE: usize = 0;
    pub(crate) const ACTIONS: usize = 1;
    pub(crate) const SIDE: usize = 2;
    pub(crate) const PAGE: usize = 3;
}

/// The result in one word. A recovery does not always say how it went.
pub(crate) const fn result_word(report: &OperationReport) -> &'static str {
    match (report.success, report.confirmed) {
        (true, true) => "PASS",
        (true, false) => "SENT",
        (false, _) => "FAIL",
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
        if self.tour.is_none() {
            self.shortcuts(&ctx);
            self.dropped_files(&ctx);
        }

        motion::begin_frame(&ctx);
        if self.tour.is_some() {
            self.welcome(ui);
            // So that the window comes in after it.
            self.pages = Scene::default();
        } else {
            self.layout(ui);
        }
        self.look.finish(ui, theme::look(ui));

        self.drop_target(&ctx);
        self.show_dialogs(&ctx);
        self.files
            .show(&ctx, frame, self.settings.firmware_folder.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use rustodin_logging::LogHub;
    use rustodin_simulator::{Scenario, SimulatedDevice};
    use rustodin_storage::{Paths, Storage};

    use super::*;

    #[test]
    fn the_bottom_bar_follows_what_happens() {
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

        let mut hint = |session_used| {
            let snapshot = Snapshot {
                session_used,
                ..Snapshot::default()
            };
            gui.handle(&ctx, Message::App(Event::Changed(Arc::new(snapshot))));
            gui.next_step()
        };
        assert_eq!(hint(true), Some("gui.hint.session_used"));
        assert_eq!(hint(false), Some("gui.hint.load"));
    }

    #[test]
    fn start_offers_the_permission_that_is_missing() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().expect("a temporary folder");
        let storage = |name| Storage::new(Paths::at(dir.path().join(name)));
        let mut app = App::new(storage("app"), LogHub::default(), Box::new(|_| {}));
        app.enter_simulator(Scenario::Success, SimulatedDevice::new(Scenario::Success));
        app.load_samples(false);
        app.analyze_with_device();
        // What a physical device would show.
        let physical = Snapshot {
            simulator: None,
            ..app.snapshot()
        };

        let window = storage("window");
        let worker = Worker::start(&ctx, false, |sink| {
            App::new(window, LogHub::default(), sink)
        });
        let mut gui = Rustodin::new(&ctx, worker);
        let show = |gui: &mut Rustodin, snapshot: &Snapshot| {
            let snapshot = Arc::new(snapshot.clone());
            gui.handle(&ctx, Message::App(Event::Changed(snapshot)));
        };
        gui.dialogs.clear();
        show(&mut gui, &physical);
        assert_eq!(gui.start_blocker(), Some(ErrorCode::SecNotAuthorized));
        assert_eq!(gui.next_step(), Some("gui.hint.allow"));
        gui.ask_to_start();
        assert!(matches!(
            gui.dialogs.pop(),
            Some(Dialog::AllowHardware {
                then: Afterwards::Start,
                ..
            })
        ));

        // The permission does not hide any other reason.
        let unchecked = Snapshot {
            report: None,
            ..physical.clone()
        };
        show(&mut gui, &unchecked);
        assert_eq!(gui.start_blocker(), Some(ErrorCode::SecBlocked));
        assert_eq!(gui.next_step(), Some("gui.hint.analyze"));
        gui.ask_to_start();
        assert!(gui.dialogs.is_empty());

        show(&mut gui, &physical);
        gui.settings.hardware_flash = true;
        assert_eq!(gui.start_blocker(), None);
        gui.ask_to_start();
        assert!(matches!(
            gui.dialogs.pop(),
            Some(Dialog::Confirm { accept: false, .. })
        ));
    }
}
