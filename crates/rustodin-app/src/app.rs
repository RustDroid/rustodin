use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rustodin_adb::{AdbError, Client, RebootTarget, find_program, start_server};
use rustodin_core::{
    AppState, Confidence, ConnectionMode, DeviceFact, DeviceProfile, ModelNumber, Sanitizer,
    Source, StateMachine, catalog,
};
use rustodin_diagnostics::{
    Coded, DeviceCondition, Diagnosis, ErrorCode, Severity, Stage, SupportReport,
};
use rustodin_firmware::{FirmwareSet, Integrity, OtaPackage};
use rustodin_logging::{Level, LogHub, LogRecord, LogView, Module, RecordBuilder};
use rustodin_pit::Pit;
use rustodin_protocol::{Direction, DownloadInfo, Link, Session, TraceEvent, Traced, Transport};
use rustodin_simulator::{Scenario, SimulatedDevice};
use rustodin_storage::{DeviceLock, Library, Paths, Settings, Storage};
use rustodin_usb::Stability;
use rustodin_validator::{Context, DeviceIdentity, Exception, Report, Verdict, evaluate};

use crate::device::Presence;
use crate::{Doubtful, Event, Found, Snapshot, scan_devices};

/// Key of the first record of a session. Versions that did not write it could
/// leave the number of the unit in the log.
const STARTED: &str = "log.started";
/// Lines of the log in a support report.
const REPORT_LINES: usize = 400;
/// Time for an ADB server that just started to list the connected device.
const ADB_START: Duration = Duration::from_secs(5);

/// Receives everything the application announces.
pub type Sink = Box<dyn FnMut(Event) + Send>;

/// The application. Every method runs to completion on the calling thread.
pub struct App {
    pub(crate) log: LogHub,
    pub(crate) storage: Storage,
    pub(crate) settings: Settings,
    pub(crate) library: Library,
    pub(crate) machine: StateMachine,
    pub(crate) firmware: Arc<FirmwareSet>,
    pub(crate) report: Option<Arc<Report>>,
    pub(crate) device: Option<Arc<DeviceProfile>>,
    pub(crate) identity: DeviceIdentity,
    pub(crate) session: Option<Session>,
    /// Keeps other Rustodin processes away while a physical device is in use.
    pub(crate) device_lock: Option<DeviceLock>,
    pub(crate) device_pit: Option<Arc<Pit>>,
    pub(crate) device_pit_raw: Option<Arc<Vec<u8>>>,
    pub(crate) simulator: Option<(Scenario, SimulatedDevice)>,
    pub(crate) rehearsed: bool,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) presence: Presence,
    /// The last device identified over ADB, kept for the restart into
    /// Download Mode, where the model is not always reported.
    remembered: Option<DeviceProfile>,
    pub(crate) expecting_restart: bool,
    other_brand: Option<String>,
    /// The running flash was started in spite of what the analysis says.
    pub(crate) accepting: bool,
    pub(crate) doubtful: Option<Arc<Doubtful>>,
    pub(crate) sideload: Option<Arc<OtaPackage>>,
    pub(crate) last_install_logs: Option<PathBuf>,
    pub(crate) adb: Client,
    /// Whether the ADB server answered the last time.
    adb_answers: bool,
    /// The server was started for a device once. More would fight with who
    /// stops it on purpose.
    adb_started: bool,
    stability: Stability,
    last_problem: Option<Arc<Diagnosis>>,
    sink: Sink,
}

impl fmt::Debug for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App")
            .field("state", &self.machine.state())
            .finish_non_exhaustive()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Also after a panic in the middle of a write. Nothing continues it.
        crate::interrupt::follow(AppState::Disconnected);
    }
}

impl App {
    /// Opens the application with the data of the current user, writing the log
    /// of this session to disk.
    #[must_use]
    pub fn for_user(sink: Sink) -> Self {
        let paths = Paths::detect();
        let mut sanitizer = Sanitizer::new();
        if let Some(home) = Paths::home() {
            sanitizer = sanitizer.with_home(home.to_string_lossy());
        }
        let log = LogHub::new(sanitizer);
        let session = log.open_session(&paths.logs());
        log.write(
            RecordBuilder::new(Level::Info, Module::App, STARTED)
                .arg("version", crate::VERSION)
                .arg("system", std::env::consts::OS),
        );
        let mut app = Self::new(Storage::new(paths), log, sink);
        if let Err(error) = session {
            app.problem(Diagnosis::new(
                ErrorCode::CfgWrite,
                Stage::Startup,
                error.to_string(),
            ));
        }
        app
    }

    #[must_use]
    pub fn new(storage: Storage, log: LogHub, sink: Sink) -> Self {
        let (settings, settings_error) = storage.settings();
        let (library, library_error) = storage.library();
        let mut app = Self {
            log,
            storage,
            settings,
            library,
            machine: StateMachine::new(),
            firmware: Arc::default(),
            report: None,
            device: None,
            identity: DeviceIdentity::Reported,
            session: None,
            device_lock: None,
            device_pit: None,
            device_pit_raw: None,
            simulator: None,
            rehearsed: false,
            cancel: Arc::default(),
            presence: Presence::Nothing,
            remembered: None,
            expecting_restart: false,
            other_brand: None,
            accepting: false,
            doubtful: None,
            sideload: None,
            last_install_logs: None,
            adb: Client::default(),
            adb_answers: false,
            adb_started: false,
            stability: Stability::default(),
            last_problem: None,
            sink,
        };
        app.log.set_trace(app.settings.technical_log);
        for error in [settings_error, library_error].into_iter().flatten() {
            app.problem(Diagnosis::of(&error, Stage::Startup));
        }
        app
    }

    /// Uses another ADB server. For tests.
    #[must_use]
    pub const fn with_adb(mut self, client: Client) -> Self {
        self.adb = client;
        self
    }

    /// Changes settings for this run only, without saving them.
    pub fn adjust(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.log.set_trace(self.settings.technical_log);
    }

    #[must_use]
    pub const fn log(&self) -> &LogHub {
        &self.log
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    #[must_use]
    pub const fn library(&self) -> &Library {
        &self.library
    }

    #[must_use]
    pub const fn storage(&self) -> &Storage {
        &self.storage
    }

    #[must_use]
    pub const fn adb(&self) -> Client {
        self.adb
    }

    #[must_use]
    pub const fn state(&self) -> AppState {
        self.machine.state()
    }

    #[must_use]
    pub const fn is_simulating(&self) -> bool {
        self.simulator.is_some()
    }

    /// Setting this stops reading and checking files. A write is never stopped.
    #[must_use]
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    pub fn update_settings(&mut self, settings: Settings) {
        self.log.set_trace(settings.technical_log);
        self.settings = settings;
        if let Err(error) = self.storage.save_settings(&self.settings) {
            self.problem(Diagnosis::of(&error, Stage::Settings));
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let mut stability = self.stability.clone();
        Snapshot {
            state: self.machine.state(),
            device: self.device.clone(),
            identity: self.identity,
            port: self
                .simulator
                .as_ref()
                .map(|_| "SIM".to_owned())
                .or_else(|| self.presence.port()),
            simulator: self.simulator.as_ref().map(|(scenario, _)| *scenario),
            session_open: self.session.is_some(),
            session_used: self.session.is_none() && self.session_used(),
            firmware: Arc::clone(&self.firmware),
            report: self.report.clone(),
            device_pit: self.device_pit.clone(),
            device_pit_raw: self.device_pit_raw.clone(),
            last_problem: self.last_problem.clone(),
            unstable_usb: stability.is_unstable(Instant::now()),
            rehearsed: self.rehearsed,
            other_brand: self.other_brand.clone(),
            doubtful: self.doubtful.clone(),
            sideload: self.sideload.clone(),
            adb_answers: self.adb_answers,
            install_logs: self.last_install_logs.clone(),
        }
    }

    pub(crate) fn exception(&self) -> Option<Exception> {
        self.report.as_ref()?.exception
    }

    /// Whether the user took the responsibility for what the report says, and
    /// the report allows that.
    pub(crate) fn accepted(&self) -> bool {
        self.accepting && self.exception().is_some()
    }

    pub(crate) fn emit(&mut self, event: Event) {
        (self.sink)(event);
    }

    pub(crate) fn publish(&mut self) {
        let snapshot = Arc::new(self.snapshot());
        self.emit(Event::Changed(snapshot));
    }

    pub(crate) fn info(&self, module: Module, key: &str) -> RecordBuilder {
        RecordBuilder::new(Level::Info, module, key)
    }

    /// Logs and shows a failure.
    pub(crate) fn problem(&mut self, diagnosis: Diagnosis) {
        let level = match diagnosis.code.severity() {
            Severity::Warning => Level::Warning,
            Severity::Error => Level::Error,
            Severity::Critical => Level::Critical,
        };
        let name = diagnosis.code.text(self.settings.lang()).name;
        self.log.write(
            RecordBuilder::new(level, Module::App, name)
                .stage(diagnosis.stage)
                .code(diagnosis.code)
                .details(diagnosis.original.clone()),
        );
        self.last_problem = Some(Arc::new(diagnosis.clone()));
        self.emit(Event::Problem(diagnosis));
    }

    /// Moves the state machine. A refused step becomes a visible problem.
    pub(crate) fn go(&mut self, state: AppState) -> bool {
        if self.machine.state() == state {
            return true;
        }
        match self.machine.go(state) {
            Ok(transition) => {
                crate::interrupt::follow(state);
                self.log.write(
                    RecordBuilder::new(Level::Debug, Module::App, "log.state")
                        .arg("from", format!("{:?}", transition.from))
                        .arg("to", format!("{:?}", transition.to)),
                );
                self.publish();
                true
            }
            Err(error) => {
                self.problem(Diagnosis::of(&error, Stage::Startup));
                false
            }
        }
    }

    /// The state to return to when nothing is running.
    pub(crate) fn settle(&mut self) {
        let checked = self
            .firmware
            .packages()
            .all(|(_, p)| p.integrity != Integrity::NotChecked);
        let ready = checked
            && (self.accepted()
                || self
                    .report
                    .as_ref()
                    .is_some_and(|r| r.verdict != Verdict::Incompatible));
        let connected = self.device.is_some();
        let target = match self.machine.state() {
            state if state.is_critical() => return,
            // Validation is the only way into Ready.
            AppState::Validating | AppState::Simulating if ready => AppState::Ready,
            AppState::Ready if ready => AppState::Ready,
            _ if connected => AppState::Connected,
            _ => AppState::Disconnected,
        };
        if self.machine.state().can_become(target) || self.machine.state() == target {
            self.go(target);
        }
        self.publish();
    }

    /// Starting something new acknowledges a failed write.
    pub(crate) fn acknowledge(&mut self) {
        if self.machine.state() == AppState::RecoveryRequired {
            self.settle();
        }
    }

    // ---- device ----------------------------------------------------------

    /// Reacts to what [`crate::scan_devices`] saw. Does nothing while an
    /// operation runs or the simulator is on.
    pub fn observe(&mut self, found: &Found) {
        if self.simulator.is_some() || self.machine.state().is_busy() {
            return;
        }
        let mut presence = found.presence();
        presence.complete(&self.presence);
        let answers = if found.asked_adb {
            found.adb_error.is_none()
        } else {
            self.adb_answers
        };
        let news = answers != self.adb_answers;
        self.adb_answers = answers;
        self.notice_other_brand(&presence, found);
        if presence == self.presence {
            if news {
                self.publish();
            }
            return;
        }
        let had_device = self.presence != Presence::Nothing;
        self.presence = presence.clone();
        self.close_session();
        if !matches!(presence, Presence::Download(_)) {
            self.storage.forget_session();
        }
        self.rehearsed = false;
        if presence == Presence::Nothing {
            if had_device && !self.expecting_restart {
                self.stability.dropped(Instant::now());
            }
            self.device = None;
            self.log.write(self.info(Module::Usb, "log.device_gone"));
            self.reevaluate();
            self.settle();
            if self.stability.is_unstable(Instant::now()) {
                self.problem(Diagnosis::new(
                    ErrorCode::UsbUnstable,
                    Stage::Detection,
                    "repeated disconnections",
                ));
            }
            return;
        }
        if let Some(code) = presence.problem() {
            self.device = None;
            self.problem(Diagnosis::new(
                code,
                Stage::Detection,
                "several devices in Download Mode",
            ));
            self.settle();
            return;
        }
        self.expecting_restart = false;
        self.identify(&presence);
    }

    /// Says once that the connected phone is not a Samsung.
    fn notice_other_brand(&mut self, presence: &Presence, found: &Found) {
        let brand = match (presence, found.others.first()) {
            (Presence::Nothing, Some(phone)) => Some(phone.brand.clone()),
            _ => None,
        };
        if brand == self.other_brand {
            return;
        }
        self.other_brand.clone_from(&brand);
        if let (Some(brand), Some(phone)) = (brand, found.others.first()) {
            self.problem(
                Diagnosis::new(
                    ErrorCode::DevOtherBrand,
                    Stage::Detection,
                    format!("USB {:04X}:{:04X}", phone.vendor, phone.product),
                )
                .with("context.brand", brand),
            );
        }
        self.publish();
    }

    fn identify(&mut self, presence: &Presence) {
        let Some(mut profile) = presence.basic_profile() else {
            return;
        };
        self.log.write(
            self.info(Module::Usb, "log.device_found")
                .arg("port", presence.port().unwrap_or_default())
                .arg("mode", self.settings.lang().t(profile.mode.key())),
        );
        self.device = Some(Arc::new(profile.clone()));
        if self.machine.state() == AppState::Disconnected {
            self.go(AppState::Connected);
        }
        self.identity = DeviceIdentity::Reported;
        match presence {
            Presence::Adb(adb, _) => {
                self.log.hide(&adb.serial);
                match self.adb.identify(adb) {
                    Ok(full) => {
                        for (fact, value) in full.facts {
                            profile.set(fact, value.value, value.source, value.confidence);
                        }
                        // A recovery says less than Android did a moment ago.
                        let same = self.remembered.as_ref().is_some_and(|known| {
                            known.text(DeviceFact::Serial) == Some(adb.serial.as_str())
                        });
                        if same {
                            self.carry_over(&mut profile);
                        }
                        self.remembered = Some(profile.clone());
                    }
                    Err(error) => self.problem(Diagnosis::of(&error, Stage::Identification)),
                }
            }
            Presence::Download(usb) => {
                if self.carry_over(&mut profile) {
                    self.identity = DeviceIdentity::CarriedOver;
                }
                // After a session the device waits for something else. Linux
                // gives each connection a new address. Other systems may repeat
                // it, so the mark can be of an earlier visit, and an answer
                // tells that this one is new.
                let reliable = cfg!(target_os = "linux");
                let fresh = !reliable || !self.storage.had_session(&usb.location());
                if self.settings.ask_download_mode && fresh && self.greet(&mut profile) {
                    self.storage.forget_session();
                }
            }
            _ => {}
        }
        self.set_device(profile);
    }

    /// Fills in what the device said before it restarted.
    fn carry_over(&self, profile: &mut DeviceProfile) -> bool {
        let Some(known) = &self.remembered else {
            return false;
        };
        for (fact, value) in &known.facts {
            // Battery and similar readings are old by now.
            let old = matches!(
                fact,
                DeviceFact::BatteryLevel | DeviceFact::BatteryTemperature | DeviceFact::UsbSpeed
            );
            if !old && !profile.facts.contains_key(fact) {
                let text = value.value.clone();
                profile.set(*fact, text, value.source, Confidence::Medium);
            }
        }
        true
    }

    /// Asks a device that just entered Download Mode for its model.
    ///
    /// It is one question that only reads, sent before the handshake, as other
    /// tools do on every connection. Without an answer the device stays
    /// unidentified, which is not an error. Returns whether it answered.
    fn greet(&mut self, profile: &mut DeviceProfile) -> bool {
        // The system may still be giving access to a device that just appeared.
        let mut transport = self.traced();
        for _ in 0..3 {
            if transport.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(400));
            transport = self.traced();
        }
        let answer = transport.and_then(ask);
        self.device_lock = None;
        match &answer {
            Ok(info) => self.learn(profile, info),
            Err(diagnosis) => self.log.write(
                RecordBuilder::new(Level::Warning, Module::Protocol, "log.no_download_info")
                    .stage(Stage::Identification)
                    .code(diagnosis.code)
                    .details(diagnosis.original.clone()),
            ),
        }
        answer.is_ok()
    }

    /// Adds what a device in Download Mode said about itself.
    fn learn(&mut self, profile: &mut DeviceProfile, info: &DownloadInfo) {
        for key in DownloadInfo::PERSONAL {
            if let Some(value) = info.get(key) {
                self.log.hide(value);
            }
        }
        let model = info.get("MODEL").and_then(ModelNumber::parse);
        if let Some(model) = &model {
            if profile.model().is_some_and(|known| known != *model) {
                // What was carried over belongs to another device.
                profile.facts.retain(|_, value| value.source == Source::Usb);
                self.remembered = None;
            }
            self.identity = DeviceIdentity::Reported;
        }
        let facts = [
            (
                DeviceFact::Model,
                model
                    .as_ref()
                    .map(ModelNumber::as_str)
                    .or(info.get("MODEL")),
            ),
            (DeviceFact::Bootloader, info.get("VER")),
            (DeviceFact::Csc, info.get("SALES")),
        ];
        for (fact, value) in facts {
            if let Some(value) = value {
                profile.facts.remove(&fact);
                profile.set(fact, value, Source::DownloadMode, Confidence::High);
            }
        }
        if let Some(version) = profile.bootloader() {
            let revision = version.bootloader.to_string();
            profile.facts.remove(&DeviceFact::BootloaderRevision);
            profile.set(
                DeviceFact::BootloaderRevision,
                revision,
                Source::VersionString,
                Confidence::Medium,
            );
        }
    }

    fn set_device(&mut self, mut profile: DeviceProfile) {
        name_from_catalog(&mut profile);
        if let Some(serial) = profile.text(DeviceFact::Serial) {
            self.log.hide(serial);
        }
        let model = profile.model().map(|m| m.as_str().to_owned());
        if let Some(model) = &model {
            self.log
                .write(self.info(Module::App, "log.model").arg("model", model));
        }
        self.log.set_device(model);
        self.device = Some(Arc::new(profile));
        self.reevaluate();
        self.settle();
    }

    /// Records the model or the codename the user typed. It never replaces a
    /// reported one.
    pub fn set_manual_model(&mut self, text: &str) -> bool {
        let named: Vec<_> = catalog::by_codename(text).collect();
        let model = match named.as_slice() {
            [] => ModelNumber::parse(text),
            [only] => ModelNumber::parse(only.number),
            // The codename of several models does not tell which one it is.
            _ => None,
        };
        if model.is_none() && named.is_empty() {
            return false;
        }
        let mut profile = self.device.as_deref().cloned().unwrap_or_default();
        if profile.model().is_some() && self.identity == DeviceIdentity::Reported {
            return false;
        }
        profile.facts.remove(&DeviceFact::Model);
        // Names that came from an earlier answer go too, but not the ones the
        // device gave.
        profile
            .facts
            .retain(|_, value| !matches!(value.source, Source::VersionString | Source::Catalog));
        let (fact, value) = match &model {
            Some(model) => (DeviceFact::Model, model.as_str().to_owned()),
            None => (DeviceFact::Codename, text.trim().to_ascii_lowercase()),
        };
        profile.set(fact, value, Source::VersionString, Confidence::Low);
        self.identity = DeviceIdentity::Manual;
        self.set_device(profile);
        true
    }

    /// Restarts a running device through ADB.
    pub fn reboot(&mut self, target: RebootTarget) {
        let Presence::Adb(device, _) = self.presence.clone() else {
            let condition = DeviceCondition::NotContacted;
            self.problem(
                Diagnosis::new(
                    ErrorCode::AdbCommand,
                    Stage::Tools,
                    "no authorized ADB device",
                )
                .on_device(condition),
            );
            return;
        };
        match self.adb.reboot(&device.serial, target) {
            Ok(()) => {
                self.expecting_restart = true;
                self.log.write(
                    self.info(Module::Adb, "log.reboot")
                        .arg("target", format!("{target:?}")),
                );
            }
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Tools)),
        }
    }

    /// Starts the ADB server with the `adb` found on this computer.
    pub fn start_adb(&mut self) {
        let result = find_program(&self.storage.paths().platform_tools())
            .ok_or(AdbError::NotInstalled)
            .and_then(|program| start_server(&program));
        match result {
            Ok(()) => self.log.write(self.info(Module::Adb, "log.adb_started")),
            Err(error) => self.problem(Diagnosis::of(&error, Stage::Tools)),
        }
    }

    /// Starts the ADB server if the connected device offers ADB, no server
    /// answers and this computer has the program. Only once, and without a
    /// problem on the screen, because the user did not ask for it.
    ///
    /// Returns whether it is worth looking again.
    pub fn start_adb_for_device(&mut self, found: &Found) -> bool {
        let missing = matches!(found.adb_error, Some(AdbError::NoServer(_)));
        let idle = self.simulator.is_none() && !self.machine.state().is_busy();
        if self.adb_started || !missing || !idle || !self.presence.waits_for_adb() {
            return false;
        }
        let Some(program) = find_program(&self.storage.paths().platform_tools()) else {
            return false;
        };
        self.adb_started = true;
        match start_server(&program) {
            Ok(()) => {
                self.log.write(self.info(Module::Adb, "log.adb_started"));
                true
            }
            Err(error) => {
                let code = error.code();
                let name = code.text(self.settings.lang()).name;
                self.log.write(
                    RecordBuilder::new(Level::Warning, Module::Adb, name)
                        .code(code)
                        .details(error.to_string()),
                );
                false
            }
        }
    }

    /// Looks at the devices, for who does not watch them all the time.
    pub fn look(&mut self) -> Found {
        let mut found = scan_devices(&self.adb);
        self.observe(&found);
        if self.start_adb_for_device(&found) {
            let deadline = Instant::now() + ADB_START;
            while self.presence.waits_for_adb() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(250));
                found = scan_devices(&self.adb);
                self.observe(&found);
            }
        }
        found
    }

    /// Forgets everything known about the connection, so that the next scan
    /// identifies the device again.
    pub fn refresh(&mut self) {
        if self.machine.state().is_busy() || self.simulator.is_some() {
            return;
        }
        self.close_session();
        self.presence = Presence::Nothing;
        self.device = None;
        self.settle();
    }

    // ---- simulator -------------------------------------------------------

    /// Replaces the physical device with the simulated one.
    pub fn enter_simulator(&mut self, scenario: Scenario, device: SimulatedDevice) {
        if self.machine.state().is_busy() {
            return;
        }
        self.close_session();
        self.simulator = Some((scenario, device));
        self.identity = DeviceIdentity::Reported;
        self.log.write(
            RecordBuilder::new(Level::Warning, Module::App, "log.simulator_on")
                .arg("scenario", self.settings.lang().t(scenario.key())),
        );
        if self.machine.state() == AppState::Disconnected {
            self.device = Some(Arc::default());
            self.go(AppState::Connected);
        }
        self.set_device(rustodin_simulator::profile(scenario));
    }

    pub fn leave_simulator(&mut self) {
        if self.machine.state().is_busy() || self.simulator.take().is_none() {
            return;
        }
        self.close_session();
        self.presence = Presence::Nothing;
        self.device = None;
        self.log.set_device(None);
        self.log.write(self.info(Module::App, "log.simulator_off"));
        self.reevaluate();
        self.settle();
    }

    // ---- session ---------------------------------------------------------

    pub(crate) fn close_session(&mut self) {
        self.session = None;
        self.device_lock = None;
        self.device_pit = None;
        self.device_pit_raw = None;
        self.rehearsed = false;
    }

    fn transport(&mut self) -> Result<Box<dyn Transport>, Diagnosis> {
        if let Some((_, device)) = &self.simulator {
            return Ok(Box::new(device.connect()));
        }
        let Presence::Download(usb) = &self.presence else {
            return Err(Diagnosis::new(
                ErrorCode::DevMode,
                Stage::Connection,
                "no device in Download Mode",
            ));
        };
        let Some(lock) = self.storage.lock_device() else {
            return Err(Diagnosis::new(
                ErrorCode::DrvBusy,
                Stage::Connection,
                "another Rustodin process is using the device",
            ));
        };
        let transport =
            rustodin_usb::open(usb).map_err(|e| Diagnosis::of(&e, Stage::Connection))?;
        self.device_lock = Some(lock);
        Ok(transport)
    }

    fn traced(&mut self) -> Result<Box<dyn Transport>, Diagnosis> {
        let log = self.log.clone();
        Ok(Box::new(Traced::new(
            self.transport()?,
            move |event: TraceEvent| {
                let key = match (event.direction, &event.head) {
                    (Direction::Sent, _) => "log.sent",
                    (Direction::Received, Some(_)) => "log.received",
                    (Direction::Received, None) => "log.received_private",
                };
                let mut record =
                    RecordBuilder::new(Level::Trace, Module::Protocol, key).arg("bytes", event.len);
                if let Some(head) = event.head {
                    record = record.details(format!("{head:02x?}"));
                }
                log.write(record);
            },
        )))
    }

    /// Asks a device in Download Mode to describe itself, before a session is
    /// open. The user asks for this when the automatic question had no answer.
    pub fn query_download_info(&mut self) {
        if self.session.is_some() {
            self.problem(Diagnosis::new(
                ErrorCode::SysState,
                Stage::Tools,
                "a session is already open",
            ));
            return;
        }
        let answer = self.traced().and_then(ask);
        self.device_lock = None;
        let info = match answer {
            Ok(info) => info,
            Err(diagnosis) => return self.problem(diagnosis),
        };
        let mut profile = self.device.as_deref().cloned().unwrap_or_default();
        self.learn(&mut profile, &info);
        self.set_device(profile);
    }

    /// Opens a session, if none is open, and reads the partition table.
    pub fn read_pit(&mut self) -> bool {
        match self.ensure_pit() {
            Ok(()) => {
                self.reevaluate();
                self.settle();
                true
            }
            Err(diagnosis) => {
                self.close_session();
                self.problem(diagnosis);
                self.publish();
                false
            }
        }
    }

    pub(crate) fn ensure_pit(&mut self) -> Result<(), Diagnosis> {
        if self.session.is_some() && self.device_pit.is_some() {
            return Ok(());
        }
        self.open_and_read()
            .inspect_err(|_| self.device_lock = None)
    }

    fn open_and_read(&mut self) -> Result<(), Diagnosis> {
        let at = |stage| {
            move |e: rustodin_protocol::ProtocolError| {
                Diagnosis::of(&e, stage).on_device(DeviceCondition::OnlyRead)
            }
        };
        let mut session = match self.session.take() {
            Some(session) => session,
            None => {
                self.log.write(
                    self.info(Module::Protocol, "log.connecting")
                        .stage(Stage::Connection),
                );
                let link = Link::new(self.traced()?);
                if let Presence::Download(usb) = &self.presence
                    && self.simulator.is_none()
                {
                    self.storage.mark_session(&usb.location());
                }
                link.begin().map_err(at(Stage::Connection))?
            }
        };
        let capabilities = session.capabilities();
        self.log.write(
            RecordBuilder::new(Level::Debug, Module::Protocol, "log.session")
                .arg("version", capabilities.protocol_version())
                .arg("part", capabilities.part_len)
                .details(format!("{:#010x}", capabilities.raw)),
        );
        let (pit, raw) = session.read_pit().map_err(at(Stage::PitRead))?;
        self.log.write(
            RecordBuilder::new(Level::Success, Module::Protocol, "log.pit_read")
                .stage(Stage::PitRead)
                .arg("count", pit.entries.len()),
        );
        self.session = Some(session);
        self.device_pit = Some(Arc::new(pit));
        self.device_pit_raw = Some(Arc::new(raw));
        Ok(())
    }

    pub fn clear_history(&mut self) {
        if let Err(error) = self.storage.clear_history() {
            self.problem(Diagnosis::of(&error, Stage::Settings));
        }
    }

    /// Returns whether the file was written. A failure is also shown.
    pub fn save_text(&mut self, path: &Path, text: &str) -> bool {
        self.save(path, text.as_bytes())
    }

    /// Saves the partition table exactly as received.
    pub fn save_pit(&mut self, path: &Path) {
        if let Some(raw) = self.device_pit_raw.clone() {
            self.save(path, &raw);
        }
    }

    fn save(&mut self, path: &Path, bytes: &[u8]) -> bool {
        match std::fs::write(path, bytes) {
            Ok(()) => {
                self.log.write(
                    self.info(Module::Storage, "log.saved")
                        .arg("file", path.display()),
                );
                true
            }
            Err(error) => {
                self.problem(Diagnosis::new(
                    ErrorCode::IoWrite,
                    Stage::Tools,
                    error.to_string(),
                ));
                false
            }
        }
    }

    // ---- compatibility ---------------------------------------------------

    /// Recomputes the report from what is known now.
    pub(crate) fn reevaluate(&mut self) {
        if self.report.is_none() && self.firmware.is_empty() {
            return;
        }
        if self.firmware.is_empty() {
            self.report = None;
            return;
        }
        let known = self
            .device
            .as_deref()
            .filter(|d| !d.facts.is_empty() || d.mode != ConnectionMode::Disconnected);
        self.report = Some(Arc::new(evaluate(&Context {
            device: known,
            identity: self.identity,
            device_pit: self.device_pit.as_deref(),
            firmware: &self.firmware,
        })));
    }

    /// Text for asking for help. It leaves out whatever identifies the user or
    /// the unit.
    #[must_use]
    pub fn support_report(&self) -> String {
        let lang = self.settings.lang();
        let mut records = self.log.view().records;
        if !records.iter().any(|r| is_work(r)) {
            // Asking for help usually comes after closing the program, or after
            // another run of the command line.
            let mut earlier = self.last_work();
            earlier.append(&mut records);
            records = earlier;
        }
        let recent = records.len().saturating_sub(REPORT_LINES);
        SupportReport {
            version: crate::VERSION,
            device: self.device.as_deref(),
            firmware: self
                .firmware
                .packages()
                .map(|(s, p)| (s.to_string(), p.file_name()))
                .collect(),
            verdict: self
                .report
                .as_ref()
                .map(|r| lang.t(r.verdict.key()).to_owned()),
            diagnosis: self.last_problem.as_deref(),
            operation: self.storage.history().first().map(|e| e.describe(lang)),
            since: records.get(recent).map(|r| r.at),
            log: records[recent..]
                .iter()
                .map(|r| r.line(lang, true))
                .collect(),
        }
        .render(lang, &self.log.sanitizer())
    }

    /// The log of the last session that talked to a device or read a firmware
    /// to the end.
    fn last_work(&self) -> Vec<Arc<LogRecord>> {
        const LOOK_AT: usize = 30;
        let current = self.log.session_path();
        let earlier = self.storage.log_sessions().into_iter();
        earlier
            .filter(|path| Some(path) != current.as_ref())
            .take(LOOK_AT)
            .filter_map(|path| LogView::load(&path).ok())
            .map(|session| session.records)
            .find(|records| {
                records.first().is_some_and(|r| r.key == STARTED)
                    && records.iter().any(|r| is_work(r))
            })
            .unwrap_or_default()
    }

    /// Whether the connected device already had its session. It takes only one
    /// for each visit to Download Mode.
    #[must_use]
    pub fn session_used(&self) -> bool {
        matches!(&self.presence, Presence::Download(usb)
            if self.simulator.is_none() && self.storage.had_session(&usb.location()))
    }

    pub(crate) fn begin_cancellable(&self) {
        self.cancel.store(false, Ordering::Relaxed);
    }

    pub(crate) fn fail(&mut self, diagnosis: Diagnosis) {
        self.problem(diagnosis);
        self.go(AppState::Failed);
    }

    pub(crate) fn coded_failure(&mut self, error: &(impl Coded + std::error::Error), stage: Stage) {
        self.fail(Diagnosis::of(error, stage));
    }
}

fn is_work(record: &LogRecord) -> bool {
    matches!(record.module, Module::Flash | Module::Protocol)
}

fn ask(transport: Box<dyn Transport>) -> Result<DownloadInfo, Diagnosis> {
    Link::new(transport)
        .device_info()
        .map_err(|e| Diagnosis::of(&e, Stage::Identification).on_device(DeviceCondition::OnlyRead))
}

/// Completes the commercial name and the codename from the built-in list. What
/// the device says about itself is never replaced.
fn name_from_catalog(profile: &mut DeviceProfile) {
    let named = [DeviceFact::MarketingName, DeviceFact::Codename];
    // They may belong to a model that was typed before.
    for fact in named {
        if profile
            .get(fact)
            .is_some_and(|v| v.source == Source::Catalog)
        {
            profile.facts.remove(&fact);
        }
    }
    let known = profile.model().and_then(|m| catalog::find(m.as_str()));
    let Some(known) = known else {
        // A recovery often knows the codename and not the model.
        let name = profile
            .text(DeviceFact::Codename)
            .and_then(catalog::name_of_codename);
        if let (Some(name), None) = (name, profile.get(DeviceFact::MarketingName)) {
            let fact = DeviceFact::MarketingName;
            profile.set(fact, name, Source::Catalog, Confidence::Medium);
        }
        return;
    };
    for (fact, value) in named.into_iter().zip([known.name, known.codename]) {
        if profile.get(fact).is_none() {
            profile.set(fact, value, Source::Catalog, Confidence::Medium);
        }
    }
}
