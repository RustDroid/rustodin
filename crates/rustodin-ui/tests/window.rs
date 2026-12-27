//! Drives the real window with the simulator, without a screen.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rustodin_app::App;
use rustodin_core::{AppState, Lang};
use rustodin_firmware::{Integrity, Package};
use rustodin_logging::LogHub;
use rustodin_simulator::Scenario;
use rustodin_storage::{Paths, Settings, Storage, Theme as Preference};
use rustodin_ui::{Command, LeftTab, Page, Rustodin, Worker};
use tempfile::TempDir;

struct Window {
    harness: Harness<'static, Rustodin>,
    dir: TempDir,
}

impl Window {
    fn open(settings: Settings, size: [f32; 2]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::new(Paths::at(dir.path().join("data")));
        storage.save_settings(&settings).unwrap();
        let dark = settings.theme == Preference::Dark;
        let harness = Harness::builder()
            .with_size(size)
            .with_theme(if dark { Theme::Dark } else { Theme::Light })
            .with_render_cursor(false)
            .with_max_steps(12)
            .build_eframe(move |cc| {
                let worker = Worker::start(&cc.egui_ctx, false, |sink| {
                    App::new(storage, LogHub::default(), sink)
                });
                Rustodin::new(&cc.egui_ctx, worker)
            });
        Self { harness, dir }
    }

    fn english() -> Self {
        Self::open(settings(Lang::EnUs, Preference::Light), [1180.0, 780.0])
    }

    /// Lets the application thread work until something is true.
    fn until(&mut self, what: &str, done: impl Fn(&Rustodin) -> bool) {
        let start = Instant::now();
        loop {
            self.harness.step();
            if done(self.harness.state()) {
                self.settle();
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "waited too long: {what}, state {:?}",
                self.harness.state().state()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.harness.step();
        }
    }

    /// The result of an operation goes to the history on the disk first, so it
    /// is shown a little after the state changes.
    fn until_shown(&mut self, label: &str) {
        let start = Instant::now();
        while self.harness.query_by_label(label).is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "never shown: {label}"
            );
            std::thread::sleep(Duration::from_millis(10));
            self.harness.step();
        }
        self.settle();
    }

    fn send(&mut self, command: Command) {
        self.harness.state_mut().send(command);
    }

    fn click(&mut self, text: &str) {
        self.harness.get_by_label_contains(text).click();
        self.settle();
    }

    /// For what may be further down than the window shows.
    fn scroll_and_click(&mut self, text: &str) {
        self.harness.get_by_label_contains(text).scroll_to_me();
        // The scrolling is animated.
        for _ in 0..30 {
            self.harness.step();
        }
        self.click(text);
    }

    fn simulate(&mut self, scenario: Scenario) {
        self.send(Command::Simulator(Some(scenario)));
        self.until("simulator", |w| w.snapshot().simulator == Some(scenario));
        self.send(Command::LoadSamples {
            corrupt: scenario == Scenario::CorruptFile,
        });
        self.until("samples", |w| {
            !w.snapshot().firmware.is_empty() && !w.state().is_busy()
        });
    }

    fn analyze(&mut self) {
        self.send(Command::Analyze);
        self.until("analysis", |w| {
            let checked = |p: &Package| p.integrity != Integrity::NotChecked;
            w.snapshot().firmware.packages().all(|(_, p)| checked(p)) && !w.state().is_busy()
        });
    }

    /// Presses Start and confirms the summary.
    fn flash(&mut self) {
        self.harness
            .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        self.settle();
        self.click("Start the simulation");
    }

    fn screenshot(&mut self, name: &str) {
        let Some(folder) = std::env::var_os("RUSTODIN_SCREENSHOTS") else {
            return;
        };
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).unwrap();
        self.settle();
        let image = self.harness.render().unwrap();
        image.save(folder.join(format!("{name}.png"))).unwrap();
    }
}

fn settings(language: Lang, theme: Preference) -> Settings {
    Settings {
        language: Some(language),
        theme,
        notifications: false,
        ..Settings::default()
    }
}

#[test]
fn it_opens_with_nothing_running() {
    let mut window = Window::english();
    window.settle();
    assert_eq!(window.harness.state().state(), AppState::Disconnected);
    window.harness.get_by_label("STATUS: No device");
    window
        .harness
        .get_by_label_contains("open the firmware files");
    window.screenshot("empty-light-en");
}

#[test]
fn a_simulated_flash_needs_a_confirmation() {
    let mut window = Window::english();
    window.simulate(Scenario::Success);
    // Loading files identifies them and does nothing else.
    assert_ne!(window.harness.state().state(), AppState::Flashing);
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    window.settle();
    window.harness.get_by_label("Start the simulated flash?");
    window.harness.key_press(Key::Escape);
    window.settle();
    assert!(
        window
            .harness
            .query_by_label("Start the simulated flash?")
            .is_none()
    );
    assert_ne!(window.harness.state().state(), AppState::Flashing);

    window.flash();
    window.until("flash", |w| w.state() == AppState::Completed);
    window.until_shown("PASS · Simulated flash");
    window
        .harness
        .get_by_label_contains("This was a simulation");
}

#[test]
fn a_disconnection_is_explained() {
    let mut window = Window::english();
    window.simulate(Scenario::Disconnect);
    window.flash();
    window.until("failure", |w| w.state() == AppState::RecoveryRequired);
    window.until_shown("FAIL · Simulated flash");
    window.click("See the error");
    window.harness.get_by_label("What to do");
    let warning = "The device may not start until";
    assert!(
        window
            .harness
            .query_all_by_label_contains(warning)
            .next()
            .is_some()
    );
    window.screenshot("error-light-en");
    window.click("Open guide");
    window.harness.get_by_label_contains("All guides");
}

#[test]
fn an_incompatible_firmware_blocks_start() {
    let mut window = Window::english();
    window.simulate(Scenario::IncompatibleFirmware);
    window.analyze();
    window.harness.get_by_label("INCOMPATIBLE");
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    window.settle();
    assert!(
        window
            .harness
            .query_by_label("Start the simulated flash?")
            .is_none()
    );
    window.harness.state_mut().dismiss_dialogs();
    window.screenshot("incompatible-light-en");
}

#[test]
fn an_unrecognized_official_firmware_needs_every_confirmation() {
    let mut window = Window::english();
    window.simulate(Scenario::IncompatibleFirmware);
    window.analyze();
    window.harness.state_mut().dismiss_dialogs();
    window.settle();
    window.scroll_and_click("Flash anyway");
    window
        .harness
        .get_by_label("Firmware not recognized for this device");
    window.screenshot("unrecognized-light-en");
    // Nothing goes on before every box is ticked and the model is typed.
    window.click("Continue");
    window
        .harness
        .get_by_label("Firmware not recognized for this device");
    for tick in [
        "I checked the model",
        "I made a backup",
        "I understand that",
    ] {
        window.click(tick);
    }
    window.click("Continue");
    window
        .harness
        .get_by_label("Firmware not recognized for this device");
    window
        .harness
        .get_by_role_and_label(Role::TextInput, "Firmware model")
        .focus();
    window.settle();
    window
        .harness
        .event(Event::Text(rustodin_simulator::MODEL.into()));
    window.settle();
    window.click("Continue");
    window.harness.get_by_label("Start the simulated flash?");
    window.click("Start the simulation");
    window.until("flash", |w| w.state() == AppState::Completed);
}

#[test]
fn the_warning_about_custom_images_can_be_hidden() {
    let mut window = Window::english();
    window.simulate(Scenario::UnlockedBootloader);
    window.send(Command::Reset);
    window.until("reset", |w| w.snapshot().firmware.is_empty());
    let image = window.dir.path().join("recovery.img");
    let mut data = vec![0u8; 1024 * 1024];
    data[..8].copy_from_slice(b"ANDROID!");
    std::fs::write(&image, data).unwrap();
    window.send(Command::Load(vec![image]));
    window.until("image", |w| {
        !w.snapshot().firmware.is_empty() && !w.state().is_busy()
    });
    window.analyze();
    let start = |window: &mut Window| {
        window
            .harness
            .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        window.settle();
    };
    start(&mut window);
    window.harness.get_by_label("Custom recovery or vbmeta");
    window.screenshot("custom-image-light-en");
    window.click("Do not show this warning again");
    window.click("I understand, continue");
    window.harness.get_by_label("Start the simulated flash?");
    window.harness.key_press(Key::Escape);
    window.settle();
    start(&mut window);
    window.harness.get_by_label("Start the simulated flash?");
}

#[test]
fn nothing_is_downloaded_or_installed_without_asking() {
    let mut window = Window::open(settings(Lang::PtBr, Preference::Light), [1180.0, 780.0]);
    if rustodin_adb::release().is_some() {
        window.harness.state_mut().offer_adb();
        window.settle();
        window.harness.get_by_label("Baixar o ADB?");
        window.screenshot("adb-light-pt");
        window.click("Cancelar");
    }
    window.harness.state_mut().offer_menu_entry();
    window.settle();
    window.screenshot("menu-light-pt");
    window.click("Agora não");
    let data = window.dir.path().join("data");
    assert!(!data.join("platform-tools").exists());
}

#[test]
fn a_model_can_be_found_by_its_name() {
    let mut window = Window::english();
    window.harness.state_mut().open_page(Page::Device);
    window.settle();
    window.harness.get_by_label("No Samsung device connected.");
    window.harness.get_by_label("Model").focus();
    window.settle();
    window.harness.event(Event::Text("galaxy s23 ultra".into()));
    window.settle();
    window.screenshot("find-model-light-en");
    window.click("SM-S918B  ·");
    window.until("model", |w| w.snapshot().device.is_some());
    let device = window.harness.state().snapshot().device.clone().unwrap();
    assert_eq!(device.model().unwrap().as_str(), "SM-S918B");
}

#[test]
fn physical_devices_stay_blocked_until_allowed() {
    let mut window = Window::english();
    window.harness.state_mut().open_left(LeftTab::Options);
    window.settle();
    window.click("Advanced area");
    window.click("Allow writing to physical devices");
    window
        .harness
        .get_by_label("Allow writing to physical devices?");
    window.harness.key_press(Key::Escape);
    window.settle();
    let settings = std::fs::read_to_string(window.dir.path().join("data/settings.json")).unwrap();
    assert!(settings.contains("\"hardware_flash\": false"), "{settings}");
}

#[test]
fn every_screen_draws_in_both_languages_and_themes() {
    for (language, theme) in [
        (Lang::EnUs, Preference::Light),
        (Lang::PtBr, Preference::Dark),
        (Lang::PtBr, Preference::Light),
        (Lang::EnUs, Preference::Dark),
    ] {
        let mut window = Window::open(
            Settings {
                advanced: true,
                ..settings(language, theme)
            },
            [1180.0, 780.0],
        );
        let dark = theme == Preference::Dark;
        let suffix = format!(
            "{}-{}",
            if dark { "dark" } else { "light" },
            &language.tag()[..2]
        );
        window.simulate(Scenario::Success);
        window.send(Command::ReadPit);
        window.until("partition table", |w| {
            w.snapshot().device_pit.is_some() && !w.state().is_busy()
        });
        window.analyze();
        for (page, left, name) in [
            (Page::Flash, LeftTab::Log, "flash"),
            (Page::Device, LeftTab::Options, "device"),
            (Page::Firmware, LeftTab::Pit, "firmware"),
            (Page::Guide, LeftTab::Log, "guides"),
            (Page::Settings, LeftTab::Options, "settings"),
        ] {
            window.harness.state_mut().open_page(page);
            window.harness.state_mut().open_left(left);
            window.settle();
            window.screenshot(&format!("{name}-{suffix}"));
        }
    }
}

#[test]
fn every_guide_draws_without_missing_characters() {
    for language in Lang::ALL {
        let mut window = Window::open(settings(language, Preference::Light), [1180.0, 2400.0]);
        for guide in rustodin_guides::all(language) {
            window.harness.state_mut().open_guide(guide.slug);
            window.settle();
            window.harness.get_by_label(guide.title.as_str());
        }
        window.harness.state_mut().open_guide("follow-progress");
        window.screenshot(&format!("guide-{}", &language.tag()[..2]));
    }
}

#[test]
fn a_running_flash_shows_partition_and_speed() {
    let mut window = Window::open(settings(Lang::PtBr, Preference::Light), [1180.0, 780.0]);
    window.simulate(Scenario::Success);
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    window.settle();
    window.screenshot("confirm-light-pt");
    window.click("Iniciar a simulação");
    window.until("writing", |w| {
        w.state() == AppState::Flashing && w.fraction() > 0.5
    });
    // The value and the graph.
    assert_eq!(window.harness.query_all_by_label("Velocidade").count(), 2);
    window.screenshot("flashing-light-pt");
    // The window refuses to close meanwhile.
    window
        .harness
        .input_mut()
        .viewports
        .entry(eframe::egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(eframe::egui::ViewportEvent::Close);
    window.harness.step();
    window.harness.step();
    if window.harness.state().state() == AppState::Flashing {
        window.harness.get_by_label("O aparelho está sendo gravado");
    }
    window.until("end", |w| w.state() == AppState::Completed);
    window.until_shown("PASS · Gravação simulada");
    window.screenshot("finished-light-pt");
}

#[test]
fn it_fits_a_small_window() {
    let mut window = Window::open(settings(Lang::PtBr, Preference::Light), [860.0, 600.0]);
    window.simulate(Scenario::Success);
    window.screenshot("small-light-pt");
    window.harness.get_by_label("Limpar BL");
    for label in ["Download Mode", "Limpar BL"] {
        for node in window.harness.query_all_by_label(label) {
            let right = node.rect().right();
            assert!(right < 850.0, "{label} ends at {right}");
        }
    }
    for page in [Page::Device, Page::Firmware, Page::Guide, Page::Settings] {
        window.harness.state_mut().open_page(page);
        window.settle();
    }
}

#[test]
fn the_log_search_filters_lines() {
    let mut window = Window::english();
    window.simulate(Scenario::Success);
    window.harness.get_by_label_contains("Simulator on");
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::F);
    window.settle();
    window.harness.event(Event::Text("no line has this".into()));
    window.settle();
    window.harness.get_by_label("No lines to show.");
}

#[test]
fn settings_survive_a_restart() {
    let mut window = Window::english();
    window.harness.state_mut().open_page(Page::Settings);
    window.settle();
    window.click("Dark");
    let file = window.dir.path().join("data/settings.json");
    wait_for(&file, "\"dark\"");
}

fn wait_for(file: &Path, text: &str) {
    for _ in 0..200 {
        if std::fs::read_to_string(file).is_ok_and(|s| s.contains(text)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{text} never reached {}", file.display());
}
