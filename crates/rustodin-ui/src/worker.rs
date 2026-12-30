//! The thread that runs the application, and the one that looks for devices.
//!
//! They are separate because looking can take long: on Windows, a refused
//! connection to the ADB server alone needs seconds. A click never waits for it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui;
use rustodin_adb::{Client, RebootTarget};
use rustodin_app::{App, Event, FlashOptions, Found, Sink, scan_devices, scan_usb};
use rustodin_core::Slot;
use rustodin_logging::LogHub;
use rustodin_simulator::{Scenario, SimulatedDevice};
use rustodin_storage::{HistoryEntry, LibraryEntry, Paths, Settings};

/// What the interface can ask for.
#[derive(Debug, Clone)]
pub enum Command {
    Load(Vec<PathBuf>),
    Assign(Slot, PathBuf),
    Clear(Slot),
    UseAlternative(Slot, PathBuf),
    /// Whether to load the files whose names are about another device.
    AnswerDoubtful(bool),
    Reset,
    Analyze,
    DryRun,
    Flash(FlashOptions),
    /// Only looks at the package.
    ChoosePackage(PathBuf),
    ForgetPackage,
    /// Installs the chosen package, which the user confirmed.
    Sideload,
    PullLogs,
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
    /// Lists the library again, looking for files that are gone.
    ListLibrary,
    ScanFolder(PathBuf),
    Favorite(PathBuf),
    Forget(PathBuf),
    ClearHistory,
    SaveReport(PathBuf),
    SaveComparison(PathBuf),
    SaveCompatibility(PathBuf),
}

/// One line of the library.
#[derive(Debug)]
pub(crate) struct Shelved {
    pub(crate) entry: LibraryEntry,
    /// The file is still where it was. Asking the disk for that is too slow to
    /// be done while drawing.
    pub(crate) present: bool,
}

/// What comes back.
#[derive(Debug)]
pub(crate) enum Message {
    App(Event),
    Library(Vec<Shelved>),
    History(Vec<HistoryEntry>),
    Connection(Found),
    /// The model typed by the user was not accepted.
    ModelRefused,
    Report(String),
}

/// What the application thread waits for.
enum Task {
    Command(Command),
    /// What is connected, and the turn in which the search began.
    Found(Found, u64),
    /// The window is gone.
    Stop,
}

/// Handle to the application thread.
#[derive(Debug)]
pub struct Worker {
    tasks: Sender<Task>,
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
        let (tasks, inbox) = mpsc::channel();
        let (outbox, messages) = mpsc::channel();
        let wake = ctx.clone();
        let events = outbox.clone();
        let app = open(Box::new(move |event| {
            // Nobody listens anymore once the window is gone.
            let _ = events.send(Message::App(event));
            wake.request_repaint();
        }));
        let worker = Self {
            tasks: tasks.clone(),
            messages,
            cancel: app.cancel_flag(),
            log: app.log().clone(),
            settings: app.settings().clone(),
            paths: app.storage().paths().clone(),
        };
        let watcher = watch.then(|| Watcher::start(app.adb(), tasks));
        let ctx = ctx.clone();
        std::thread::spawn(move || run(app, &inbox, &outbox, &ctx, watcher.as_ref()));
        worker
    }

    /// False if the application thread is gone.
    pub(crate) fn send(&self, command: Command) -> bool {
        self.tasks.send(Task::Command(command)).is_ok()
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

impl Drop for Worker {
    fn drop(&mut self) {
        // The thread that looks for devices keeps the channel open.
        let _ = self.tasks.send(Task::Stop);
    }
}

/// Shared with the thread that looks for devices.
#[derive(Debug, Default)]
struct Watch {
    /// An operation is running, the simulator is on, or the last result was not
    /// used yet. Nothing touches the USB bus meanwhile.
    paused: AtomicBool,
    /// Counts the commands. A result from before the last one is out of date.
    turn: AtomicU64,
}

struct Watcher {
    shared: Arc<Watch>,
    /// `true` also asks for the ADB server, even if it was missing before.
    wake: Sender<bool>,
}

impl Watcher {
    fn start(adb: Client, tasks: Sender<Task>) -> Self {
        let shared = Arc::new(Watch::default());
        let (wake, woken) = mpsc::channel();
        let state = Arc::clone(&shared);
        std::thread::spawn(move || watch(&adb, &state, &tasks, &woken));
        Self { shared, wake }
    }

    fn pause(&self) {
        self.shared.paused.store(true, Ordering::SeqCst);
        self.shared.turn.fetch_add(1, Ordering::SeqCst);
    }

    fn resume(&self, adb: bool) {
        self.shared.paused.store(false, Ordering::SeqCst);
        // It only stops together with this thread.
        let _ = self.wake.send(adb);
    }
}

fn watch(adb: &Client, state: &Watch, tasks: &Sender<Task>, woken: &Receiver<bool>) {
    let mut round = 0u32;
    let mut adb_works = true;
    loop {
        if !state.paused.load(Ordering::SeqCst) {
            let turn = state.turn.load(Ordering::SeqCst);
            // A missing ADB server is not tried every time.
            let found = if adb_works || round.is_multiple_of(5) {
                let found = scan_devices(adb);
                adb_works = found.adb_error.is_none();
                found
            } else {
                scan_usb()
            };
            round = round.wrapping_add(1);
            if state.turn.load(Ordering::SeqCst) == turn {
                state.paused.store(true, Ordering::SeqCst);
                if tasks.send(Task::Found(found, turn)).is_err() {
                    return;
                }
            }
        }
        match woken.recv_timeout(WATCH_INTERVAL) {
            Ok(adb) => adb_works |= adb,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn shelves(app: &App) -> Message {
    let shelve = |entry: &LibraryEntry| Shelved {
        entry: entry.clone(),
        present: entry.path.exists(),
    };
    Message::Library(app.library().sorted().into_iter().map(shelve).collect())
}

fn run(
    mut app: App,
    inbox: &Receiver<Task>,
    outbox: &Sender<Message>,
    ctx: &egui::Context,
    watcher: Option<&Watcher>,
) {
    let send = |message| {
        let _ = outbox.send(message);
        ctx.request_repaint();
    };
    send(shelves(&app));
    send(Message::History(app.storage().history()));
    loop {
        let command = match inbox.recv() {
            Ok(Task::Command(command)) => command,
            Ok(Task::Found(found, turn)) => {
                if let Some(watcher) = watcher {
                    if watcher.shared.turn.load(Ordering::SeqCst) == turn {
                        app.observe(&found);
                        if app.start_adb_for_device(&found) {
                            let _ = watcher.wake.send(true);
                        }
                    }
                    // The next search happens at its usual time.
                    let paused = app.is_simulating();
                    watcher.shared.paused.store(paused, Ordering::SeqCst);
                }
                continue;
            }
            Ok(Task::Stop) | Err(_) => return,
        };
        let library_changes = matches!(
            command,
            Command::Load(_)
                | Command::Assign(..)
                | Command::AnswerDoubtful(_)
                | Command::Analyze
                | Command::DryRun
                | Command::ListLibrary
                | Command::ScanFolder(_)
                | Command::Favorite(_)
                | Command::Forget(_)
                | Command::LoadSamples { .. }
        );
        let history_changes = matches!(
            command,
            Command::DryRun | Command::Flash(_) | Command::Sideload | Command::ClearHistory
        );
        let adb = matches!(command, Command::StartAdb | Command::Refresh);
        if let Some(watcher) = watcher {
            watcher.pause();
        }
        execute(&mut app, command, &send);
        if let Some(watcher) = watcher
            && !app.is_simulating()
        {
            watcher.resume(adb);
        }
        if library_changes {
            send(shelves(&app));
        }
        if history_changes {
            send(Message::History(app.storage().history()));
        }
    }
}

fn execute(app: &mut App, command: Command, send: &impl Fn(Message)) {
    match command {
        Command::Load(paths) => {
            app.load(&paths);
        }
        Command::Assign(slot, path) => app.assign(slot, &path),
        Command::Clear(slot) => app.clear_slot(slot),
        Command::UseAlternative(slot, path) => app.use_alternative(slot, &path),
        Command::AnswerDoubtful(load) => app.answer_doubtful(load),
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
        Command::ChoosePackage(path) => {
            app.choose_sideload(&path);
        }
        Command::ForgetPackage => app.clear_sideload(),
        Command::Sideload => {
            app.sideload(true);
        }
        Command::PullLogs => app.pull_install_logs(),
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
        // The answer is sent after every command that concerns the library.
        Command::ListLibrary => {}
        Command::ScanFolder(folder) => app.scan_into_library(&folder),
        Command::Favorite(path) => app.toggle_favorite(&path),
        Command::Forget(path) => app.forget(&path),
        Command::ClearHistory => app.clear_history(),
        Command::SaveReport(path) => {
            let report = app.support_report();
            app.save_text(&path, &report);
            send(Message::Report(report));
        }
        Command::SaveComparison(path) => {
            app.save_comparison(&path);
        }
        Command::SaveCompatibility(path) => {
            app.save_compatibility(&path);
        }
    }
}
