//! The thread that runs the application.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui;
use rustodin_adb::RebootTarget;
use rustodin_app::{App, Event, FlashOptions, Found, Sink, scan_devices, scan_usb};
use rustodin_core::Slot;
use rustodin_logging::LogHub;
use rustodin_simulator::{Scenario, SimulatedDevice};
use rustodin_storage::{HistoryEntry, Library, Paths, Settings};

/// What the interface can ask for.
#[derive(Debug, Clone)]
pub enum Command {
    Load(Vec<PathBuf>),
    Assign(Slot, PathBuf),
    Clear(Slot),
    UseAlternative(Slot, PathBuf),
    Reset,
    Analyze,
    DryRun,
    Flash(FlashOptions),
    ReadPit,
    SavePit(PathBuf),
    QueryDevice,
    Reboot(RebootTarget),
    StartAdb,
    Refresh,
    CheckConnection,
    SetModel(String),
    Settings(Box<Settings>),
    /// `None` goes back to physical devices.
    Simulator(Option<Scenario>),
    LoadSamples {
        corrupt: bool,
    },
    ScanFolder(PathBuf),
    Favorite(PathBuf),
    Forget(PathBuf),
    ClearHistory,
    SaveReport(PathBuf),
}

/// What comes back.
#[derive(Debug)]
pub(crate) enum Message {
    App(Event),
    Library(Library),
    History(Vec<HistoryEntry>),
    Connection(Found),
    /// The model typed by the user was not accepted.
    ModelRefused,
    Report(String),
}

/// Handle to the application thread.
#[derive(Debug)]
pub struct Worker {
    commands: Sender<Command>,
    messages: Receiver<Message>,
    cancel: Arc<AtomicBool>,
    pub(crate) log: LogHub,
    pub(crate) settings: Settings,
    pub(crate) paths: Paths,
}

const WATCH_INTERVAL: Duration = Duration::from_millis(1000);

impl Worker {
    /// `open` creates the application. `watch` keeps looking for devices.
    pub fn start(ctx: &egui::Context, watch: bool, open: impl FnOnce(Sink) -> App) -> Self {
        let (commands, inbox) = mpsc::channel();
        let (outbox, messages) = mpsc::channel();
        let wake = ctx.clone();
        let events = outbox.clone();
        let app = open(Box::new(move |event| {
            // Nobody listens anymore once the window is gone.
            let _ = events.send(Message::App(event));
            wake.request_repaint();
        }));
        let worker = Self {
            commands,
            messages,
            cancel: app.cancel_flag(),
            log: app.log().clone(),
            settings: app.settings().clone(),
            paths: app.storage().paths().clone(),
        };
        let ctx = ctx.clone();
        std::thread::spawn(move || run(app, &inbox, &outbox, &ctx, watch));
        worker
    }

    /// False if the application thread is gone.
    pub(crate) fn send(&self, command: Command) -> bool {
        self.commands.send(command).is_ok()
    }

    /// The next message, or an error if the application thread stopped.
    pub(crate) fn receive(&self) -> Result<Option<Message>, ()> {
        match self.messages.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(()),
        }
    }

    /// Stops reading or checking files. It has no effect on a write.
    pub(crate) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn run(
    mut app: App,
    inbox: &Receiver<Command>,
    outbox: &Sender<Message>,
    ctx: &egui::Context,
    watch: bool,
) {
    let send = |message| {
        let _ = outbox.send(message);
        ctx.request_repaint();
    };
    send(Message::Library(app.library().clone()));
    send(Message::History(app.storage().history()));
    let mut turn = 0u32;
    let mut adb_works = true;
    loop {
        if watch {
            // On Windows a refused local connection takes seconds, so a missing
            // ADB server is not tried every time.
            let found = if adb_works || turn.is_multiple_of(5) {
                let found = scan_devices(&app.adb());
                adb_works = found.adb_error.is_none();
                found
            } else {
                scan_usb()
            };
            turn = turn.wrapping_add(1);
            app.observe(&found);
        }
        let command = match inbox.recv_timeout(WATCH_INTERVAL) {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let library_changes = matches!(
            command,
            Command::Load(_)
                | Command::Assign(..)
                | Command::Analyze
                | Command::DryRun
                | Command::ScanFolder(_)
                | Command::Favorite(_)
                | Command::Forget(_)
                | Command::LoadSamples { .. }
        );
        let history_changes = matches!(
            command,
            Command::DryRun | Command::Flash(_) | Command::ClearHistory
        );
        if matches!(command, Command::StartAdb | Command::Refresh) {
            adb_works = true;
        }
        execute(&mut app, command, &send);
        if library_changes {
            send(Message::Library(app.library().clone()));
        }
        if history_changes {
            send(Message::History(app.storage().history()));
        }
    }
}

fn execute(app: &mut App, command: Command, send: &impl Fn(Message)) {
    match command {
        Command::Load(paths) => app.load(&paths),
        Command::Assign(slot, path) => app.assign(slot, &path),
        Command::Clear(slot) => app.clear_slot(slot),
        Command::UseAlternative(slot, path) => app.use_alternative(slot, &path),
        Command::Reset => app.reset(),
        Command::Analyze => {
            app.analyze_with_device();
        }
        Command::DryRun => {
            app.dry_run();
        }
        Command::Flash(options) => {
            app.flash(options);
        }
        Command::ReadPit => {
            app.read_pit();
        }
        Command::SavePit(path) => app.save_pit(&path),
        Command::QueryDevice => app.query_download_info(),
        Command::Reboot(target) => app.reboot(target),
        Command::StartAdb => app.start_adb(),
        Command::Refresh => app.refresh(),
        Command::CheckConnection => send(Message::Connection(scan_devices(&app.adb()))),
        Command::SetModel(model) => {
            if !app.set_manual_model(&model) {
                send(Message::ModelRefused);
            }
        }
        Command::Settings(settings) => app.update_settings(*settings),
        Command::Simulator(Some(scenario)) => {
            app.enter_simulator(scenario, SimulatedDevice::new(scenario).paced(12_000_000));
        }
        Command::Simulator(None) => app.leave_simulator(),
        Command::LoadSamples { corrupt } => app.load_samples(corrupt),
        Command::ScanFolder(folder) => app.scan_into_library(&folder),
        Command::Favorite(path) => app.toggle_favorite(&path),
        Command::Forget(path) => app.forget(&path),
        Command::ClearHistory => app.clear_history(),
        Command::SaveReport(path) => {
            let report = app.support_report();
            app.save_text(&path, &report);
            send(Message::Report(report));
        }
    }
}
