//! Drives the real window with the simulator, without a screen.

#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "../../rustodin-app/tests/phone/mod.rs"]
mod phone;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rustodin_adb::Client;
use rustodin_app::App;
use rustodin_core::{AppState, Lang};
use rustodin_diagnostics::ErrorCode;
use rustodin_firmware::{Integrity, Package, avb, ramdisk};
use rustodin_logging::LogHub;
use rustodin_simulator::Scenario;
use rustodin_storage::{Paths, Settings, Storage, Theme as Preference};
use rustodin_ui::{Command, Page, Rustodin, SideTab, Worker};
use tempfile::TempDir;

struct Window {
    harness: Harness<'static, Rustodin>,
    dir: TempDir,
}

impl Window {
    fn open(settings: Settings, size: [f32; 2]) -> Self {
        Self::build(settings, size, None)
    }

    /// Looks for devices, and finds the ones of this ADB server.
    fn build(settings: Settings, size: [f32; 2], adb: Option<Client>) -> Self {
        // With four frames a second, every animation ends in `settle`.
        Self::filmed(settings, size, adb, 0.25)
    }

    /// `frame` is the time between two frames, in seconds.
    fn filmed(settings: Settings, size: [f32; 2], adb: Option<Client>, frame: f32) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::new(Paths::at(dir.path().join("data")));
        storage.save_settings(&settings).unwrap();
        let dark = settings.theme == Preference::Dark;
        let harness = Harness::builder()
            .with_size(size)
            .with_theme(if dark { Theme::Dark } else { Theme::Light })
            .with_render_cursor(false)
            .with_max_steps(12)
            .with_step_dt(frame)
            .build_eframe(move |cc| {
                let worker = Worker::start(&cc.egui_ctx, adb.is_some(), |sink| {
                    let app = App::new(storage, LogHub::default(), sink);
                    match adb {
                        Some(client) => app.with_adb(client),
                        None => app,
                    }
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
        self.settle();
        self.photo(name);
    }

    /// Draws some frames, and keeps a picture of each one in `kept`.
    fn film(&mut self, name: &str, frames: usize, kept: &[usize]) -> usize {
        let mut most = 0;
        for frame in 1..=frames {
            self.harness.step();
            most = most.max(self.shapes());
            if kept.contains(&frame) {
                self.photo(&format!("motion-{name}-{frame:02}"));
            }
        }
        most
    }

    /// How much was drawn in the last frame.
    fn shapes(&self) -> usize {
        self.harness.output().shapes.len()
    }

    /// A picture of what is seen now, even in the middle of a movement.
    fn photo(&mut self, name: &str) {
        let Some(folder) = std::env::var_os("RUSTODIN_SCREENSHOTS") else {
            return;
        };
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let image = self.harness.render().unwrap();
        image.save(folder.join(format!("{name}.png"))).unwrap();
    }
}

fn settings(language: Lang, theme: Preference) -> Settings {
    Settings {
        language: Some(language),
        theme,
        notifications: false,
        simulator: true,
        welcomed: true,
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
        .get_by_label_contains("Open the firmware files");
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
    let warning = "the device may not start until";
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

const UNLOCK: &str = "If this was a false positive, click here to unlock the flash";

#[test]
fn an_unrecognized_official_firmware_needs_every_confirmation() {
    let mut window = Window::english();
    window.simulate(Scenario::IncompatibleFirmware);
    window.analyze();
    window.harness.state_mut().dismiss_dialogs();
    window.settle();
    let unlock = window.harness.query_by_label(UNLOCK);
    assert!(unlock.is_none(), "this one is only for custom images");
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

/// A vbmeta patched by someone, from a firmware with an older bootloader.
fn older_vbmeta() -> Vec<u8> {
    let print = "rustodin/simdevxx/simdev:14/UP1A.000000.000/T000XXXU2AWA1:user/release-keys";
    let mut data = avb::build_for_tests(&[("com.android.build.system.fingerprint", print)]);
    data[123] = 3;
    data
}

#[test]
fn a_custom_image_can_be_unlocked_with_every_confirmation() {
    let photos = [
        (Lang::PtBr, Preference::Dark, "pt"),
        (Lang::EnUs, Preference::Light, "en"),
    ];
    for (language, theme, name) in photos {
        let scenario = Scenario::UnlockedBootloader;
        let settings = settings(language, theme);
        let mut window = with_image(settings, scenario, "vbmeta.img", &older_vbmeta());
        window.harness.state_mut().dismiss_dialogs();
        window.settle();
        let blocker = window.harness.state().snapshot().flash_blocker(true);
        assert_eq!(blocker, Some(ErrorCode::SecBlocked), "Start stays blocked");
        let text = language.t("gui.false_positive.button");
        window.harness.get_by_label(text).scroll_to_me();
        window.settle();
        window.screenshot(&format!("false-positive-{name}"));
        window.click(text);
        window.screenshot(&format!("false-positive-dialog-{name}"));

        let title = language.t("gui.false_positive.title");
        let unlock = language.t("gui.false_positive.go_on");
        let model = language.t("context.device_model");
        window.click(unlock);
        window.harness.get_by_label(title);
        for tick in [
            "gui.false_positive.tick_image",
            "gui.false_positive.tick_backup",
            "gui.unrecognized.tick_risk",
        ] {
            window.click(language.t(tick));
        }
        window.click(unlock);
        window.harness.get_by_label(title);
        window
            .harness
            .get_by_role_and_label(Role::TextInput, model)
            .focus();
        window.settle();
        let typed = Event::Text(rustodin_simulator::MODEL.into());
        window.harness.event(typed);
        window.settle();
        window.click(unlock);
        assert!(window.harness.query_by_label(title).is_none());
        window.click(language.t("gui.confirm.go_simulated"));
        window.until("flash", |w| w.state() == AppState::Completed);
    }
}

/// A recovery without a signature, analyzed for a simulated device.
fn with_custom_image(settings: Settings, scenario: Scenario) -> Window {
    let mut data = vec![0u8; 1024 * 1024];
    data[..8].copy_from_slice(b"ANDROID!");
    with_image(settings, scenario, "recovery.img", &data)
}

/// One image, analyzed for a simulated device.
fn with_image(settings: Settings, scenario: Scenario, name: &str, data: &[u8]) -> Window {
    let mut window = Window::open(settings, [1180.0, 780.0]);
    window.simulate(scenario);
    window.send(Command::Reset);
    window.until("reset", |w| w.snapshot().firmware.is_empty());
    let image = window.dir.path().join(name);
    std::fs::write(&image, data).unwrap();
    window.send(Command::Load(vec![image]));
    window.until("image", |w| {
        !w.snapshot().firmware.is_empty() && !w.state().is_busy()
    });
    window.analyze();
    window
}

#[test]
fn the_warning_about_custom_images_can_be_hidden() {
    let settings = settings(Lang::EnUs, Preference::Light);
    let mut window = with_custom_image(settings, Scenario::UnlockedBootloader);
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

/// Modified systems say so on unlocked devices, so it must not block. The
/// warning comes back even for who hid it.
#[test]
fn a_bootloader_said_to_be_locked_warns_and_does_not_block() {
    let settings = Settings {
        hide_image_warning: true,
        ..settings(Lang::PtBr, Preference::Light)
    };
    let mut window = with_custom_image(settings, Scenario::Success);
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    window.settle();
    window
        .harness
        .get_by_label_contains("O Android informa que o bootloader");
    window.screenshot("custom-image-locked-light-pt");
    window.click("Entendi, continuar");
    window.harness.get_by_label("Iniciar o flash simulado?");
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
    window.harness.state_mut().open_side(SideTab::Options);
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
        for (page, side, name) in [
            (Page::Flash, SideTab::Log, "flash"),
            (Page::Sideload, SideTab::Log, "sideload"),
            (Page::Device, SideTab::Options, "device"),
            (Page::Firmware, SideTab::Pit, "firmware"),
            (Page::Guide, SideTab::Log, "guides"),
            (Page::Settings, SideTab::Options, "settings"),
        ] {
            window.harness.state_mut().open_page(page);
            window.harness.state_mut().open_side(side);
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
    window.harness.get_by_label("Limpar BL");
    for label in ["Download Mode", "Limpar BL", "Iniciar"] {
        for node in window.harness.query_all_by_label_contains(label) {
            let right = node.rect().right();
            assert!(right < 850.0, "{label} ends at {right}");
        }
    }
    for page in Page::ALL {
        window.harness.state_mut().open_page(page);
        window.settle();
        window.screenshot(&format!("small-{page:?}-light-pt").to_lowercase());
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
fn the_simulator_is_hidden_until_it_is_turned_on() {
    let mut window = Window::open(
        Settings {
            simulator: false,
            ..settings(Lang::EnUs, Preference::Light)
        },
        [1180.0, 780.0],
    );
    window.harness.state_mut().open_side(SideTab::Options);
    window.settle();
    window.harness.get_by_label("Auto Reboot");
    assert!(window.harness.query_by_label("Simulate").is_none());
    assert!(window.harness.query_by_label("Simulator").is_none());

    window.harness.state_mut().open_page(Page::Settings);
    window.settle();
    window.harness.get_by_label("Simulator").click();
    window.settle();
    window.harness.state_mut().open_page(Page::Flash);
    window.settle();
    window.harness.get_by_label("Simulate");
    window.simulate(Scenario::Success);

    // Without the option, nothing pretends to be a device either.
    window.harness.state_mut().open_page(Page::Settings);
    window.settle();
    window.harness.get_by_label("Simulator").click();
    window.until("no simulator", |w| w.snapshot().simulator.is_none());
}

#[test]
fn the_first_time_begins_with_a_tutorial() {
    let mut window = Window::open(
        Settings {
            welcomed: false,
            ..settings(Lang::PtBr, Preference::Light)
        },
        [1180.0, 780.0],
    );
    window.settle();
    window.harness.get_by_label("Bem-vindo ao Rustodin");
    window.screenshot("welcome-light-pt");
    window.click("Violeta");
    for title in [
        "Gravar o firmware",
        "Instalar por ADB Sideload",
        "Conecte o aparelho",
        "Antes de começar",
        "Se algo der errado",
    ] {
        window.harness.get_by_label("Próximo").click();
        window.settle();
        window.harness.get_by_label(title);
        window.screenshot(&format!("tour-{}-light-pt", title.len()));
    }
    window.click("Começar a usar");
    window.harness.get_by_label("Analisar");
    let file = window.dir.path().join("data/settings.json");
    wait_for(&file, "\"welcomed\": true");
    wait_for(&file, "\"violet\"");
}

#[test]
fn a_package_waits_for_the_device_and_for_a_confirmation() {
    let mut window = Window::open(settings(Lang::EnUs, Preference::Dark), [1180.0, 780.0]);
    window.harness.state_mut().open_page(Page::Sideload);
    window.settle();
    window.harness.get_by_label("Install a package");
    window.screenshot("sideload-empty-dark-en");
    let path = window.dir.path().join("lineage-23.0-r8q-signed.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("META-INF/com/android/metadata", options)
        .unwrap();
    let text = "pre-device=r8q\npost-build=samsung/r8q/r8q:16/BP2A/1:user/release-keys\n";
    std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
    zip.start_file("META-INF/com/google/android/update-binary", options)
        .unwrap();
    zip.finish().unwrap();
    window.harness.state_mut().choose_package(path);
    window.until("package", |w| w.snapshot().sideload.is_some());
    // Without a device there is nothing to confirm, and nothing starts.
    assert!(
        window
            .harness
            .query_by_label("Install this package?")
            .is_none()
    );
    window.harness.get_by_label_contains("Galaxy S20 FE");
    window.screenshot("sideload-package-dark-en");
    // With a device in Download Mode it says why it is off.
    window.simulate(Scenario::Success);
    window.harness.get_by_label("Sideload is off");
}

#[test]
fn a_package_goes_from_the_file_to_the_logs_with_one_confirmation() {
    let (client, phone) = phone::connect(phone::Phone {
        state: "device",
        says: "I:Updater process ended with RC=0\n",
        ..phone::Phone::default()
    });
    let settings = settings(Lang::PtBr, Preference::Light);
    let mut window = Window::build(settings, [1180.0, 780.0], Some(client));
    window.until("the phone", |w| w.snapshot().device.is_some());
    let path = phone::package(window.dir.path(), "r8q");
    window.harness.state_mut().choose_package(path.clone());
    window.until_shown("Instalar este pacote?");
    window.screenshot("install-light-pt");
    assert_eq!(
        phone::lock(&phone).state,
        "device",
        "choosing starts nothing"
    );

    // The other button with this name is at the bottom of the page.
    window
        .harness
        .get_all_by_label("Instalar")
        .find(|button| button.rect().center().x < 900.0)
        .unwrap()
        .click();
    window.until("the package", |w| {
        w.state() == AppState::Flashing || w.state() == AppState::Verifying
    });
    window.screenshot("installing-light-pt");
    // The phone is found again right after, so the state does not last.
    window.until_shown("PASS · ADB Sideload");
    window.screenshot("installed-light-pt");
    let sent = std::fs::read(&path).unwrap();
    assert_eq!(phone::lock(&phone).received, sent);
    assert!(window.harness.state().snapshot().install_logs.is_some());
}

#[test]
fn a_file_for_another_phone_does_not_get_in() {
    let (client, _) = phone::connect(phone::Phone {
        state: "device",
        ..phone::Phone::default()
    });
    let settings = settings(Lang::PtBr, Preference::Light);
    let mut window = Window::build(settings, [1180.0, 780.0], Some(client));
    window.until("the phone", |w| w.snapshot().device.is_some());
    let save = |window: &Window, name: &str, data: &[u8]| {
        let path = window.dir.path().join(name);
        std::fs::write(&path, data).unwrap();
        path
    };

    let recovery = ramdisk::build_for_tests("ro.product.device=r9q\n", true);
    let path = save(&window, "OrangeFox.img", &recovery);
    window.send(Command::Load(vec![path]));
    window.until_shown("Arquivo de outro aparelho");
    window.screenshot("other-device-light-pt");
    window.click("Fechar");
    assert!(window.harness.state().snapshot().firmware.is_empty());

    // Only the name says so.
    let path = save(&window, "vbmeta-r9q.img", &avb::build_for_tests(&[]));
    window.send(Command::Load(vec![path.clone()]));
    window.until_shown("Este arquivo é para este aparelho?");
    window.screenshot("doubtful-light-pt");
    window.click("Não carregar");
    window.until("the answer", |w| w.snapshot().doubtful.is_none());
    assert!(window.harness.state().snapshot().firmware.is_empty());
    window.send(Command::Load(vec![path.clone()]));
    window.until_shown("Este arquivo é para este aparelho?");
    window.harness.key_press(Key::Escape);
    window.until("the escape", |w| w.snapshot().doubtful.is_none());
    assert!(window.harness.state().snapshot().firmware.is_empty());
    window.send(Command::Load(vec![path]));
    window.until_shown("Este arquivo é para este aparelho?");
    window.click("Carregar mesmo assim");
    window.until("the file", |w| !w.snapshot().firmware.is_empty());
    window
        .harness
        .get_by_label("AP: feito para Galaxy S21 FE 5G (r9q)");
    window.screenshot("made-for-light-pt");
}

/// Sixty frames a second, to see what happens between them.
fn film(settings: Settings) -> Window {
    let mut window = Window::filmed(settings, [1180.0, 780.0], None, 1.0 / 60.0);
    window.film("", 100, &[]);
    window
}

#[test]
fn pages_slide_with_a_blur_that_can_be_turned_off() {
    let mut drawn = Vec::new();
    for (animations, motion_blur) in [(true, true), (true, false), (false, true)] {
        let mut window = film(Settings {
            animations,
            motion_blur,
            ..settings(Lang::PtBr, Preference::Light)
        });
        let name = match (animations, motion_blur) {
            (true, true) => "page",
            (true, false) => "sharp",
            _ => "still",
        };
        window.harness.state_mut().open_page(Page::Sideload);
        let moving = window.film(name, 30, &[2, 4, 6, 8, 11, 15]);
        window.film(name, 70, &[]);
        drawn.push(moving as f32 / window.shapes() as f32);
    }
    let [blurred, sharp, still] = drawn[..] else {
        panic!("{drawn:?}");
    };
    assert!(blurred > 2.0 * sharp, "{drawn:?}");
    assert!(sharp > 1.0, "{drawn:?}");
    assert!((still - 1.0).abs() < 0.1, "{drawn:?}");
}

#[test]
fn everything_else_moves_too_and_comes_to_rest() {
    let mut window = film(Settings {
        welcomed: false,
        ..settings(Lang::PtBr, Preference::Dark)
    });
    window.harness.state_mut().open_tour();
    window.film("welcome", 60, &[4, 8, 14, 20, 28, 40]);
    window.harness.get_by_label("Próximo").click();
    window.film("step", 40, &[4, 6, 8, 12, 20]);
    window.harness.get_by_label("Pular").click();
    window.film("start", 100, &[4, 8, 12]);
    window.harness.state_mut().open_side(SideTab::Options);
    window.film("tab", 40, &[3, 5, 8]);
    window.harness.state_mut().offer_menu_entry();
    window.film("dialog", 60, &[3, 6, 10]);
    window.harness.get_by_label("Agora não").click();
    window.film("close", 60, &[3, 5, 8]);
    window.harness.state_mut().open_page(Page::Settings);
    window.film("", 60, &[]);
    window.harness.get_by_label("Claro").click();
    window.film("theme", 60, &[3, 6, 10]);
    // Nothing keeps the computer busy after that.
    let viewports = &window.harness.output().viewport_output;
    let delay = viewports[&eframe::egui::ViewportId::ROOT].repaint_delay;
    assert!(delay > Duration::from_millis(100), "{delay:?}");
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
