//! This crate against a device that Linux believes to be on a cable.
//!
//! The device is the simulated one, attached by [`rustodin_simulator::usbip`].
//! Both ways to reach Download Mode run here, the bulk endpoints and the COM
//! port, although only Windows uses the second one outside the tests.
//!
//! These tests need root and two kernel modules, so they run only when asked
//! for. `docs/development/testing.md` tells how.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode};
use rustodin_firmware::{FirmwareSet, Job, Package};
use rustodin_flash::{FlashPlan, Summary, prepare, run};
use rustodin_protocol::{
    After, HardwareConsent, Link, Transport, TransportError, TransportKind, WriteAuthorization,
    wire,
};
use rustodin_simulator::usbip::{PRODUCT, Plugged, SERIAL};
use rustodin_simulator::{Scenario, SimulatedDevice, partition_table, write_samples};
use serialport::SerialPortType;
use tempfile::TempDir;

use crate::bulk::BulkTransport;
use crate::serial::SerialTransport;
use crate::{UsbDevice, UsbError, UsbMode, UsbSpeed, list};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Bulk,
    Serial,
}

/// The emulated device, and the only way these tests have to open anything.
struct Cable {
    usb: UsbDevice,
    // Dropped in this order: the device leaves before the next test begins.
    _plugged: Plugged,
    _turn: MutexGuard<'static, ()>,
}

impl Cable {
    fn plug(device: &SimulatedDevice) -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        // The last emulated device takes a moment to go. A real one never does,
        // and the tests refuse to run beside it.
        eventually("every Samsung device is disconnected", || {
            list().unwrap().samsung.is_empty().then_some(())
        });
        let plugged = device.plug().unwrap();
        let usb = eventually("the device appears", || {
            let found = list().unwrap().samsung;
            // Anything else would be a real device.
            found
                .into_iter()
                .find(|d| d.serial.as_deref() == Some(SERIAL))
        });
        eventually("the serial port appears", || {
            let ports = serialport::available_ports().unwrap();
            ports.into_iter().find(|port| {
                matches!(&port.port_type, SerialPortType::UsbPort(usb)
                    if usb.serial_number.as_deref() == Some(SERIAL))
            })
        });
        Self {
            usb,
            _plugged: plugged,
            _turn: turn,
        }
    }

    fn open(&self, way: Way) -> Result<Box<dyn Transport>, UsbError> {
        Ok(match way {
            Way::Bulk => Box::new(BulkTransport::open(&self.usb)?),
            Way::Serial => Box::new(SerialTransport::open(&self.usb)?),
        })
    }
}

fn eventually<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn firmware() -> (TempDir, FlashPlan) {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), false).unwrap();
    let mut set = FirmwareSet::new();
    for path in samples.default_choice() {
        set.place(Package::analyze(path, Job::quiet()).unwrap());
    }
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    (dir, plan)
}

fn flash(cable: &Cable, way: Way, plan: &FlashPlan) -> Result<Summary, Box<Diagnosis>> {
    // `Cable` opens the emulated device and nothing else, so there is no user
    // to ask and no phone to lose.
    let consent = HardwareConsent {
        experimental_enabled: true,
        analysis_allows: true,
        user_confirmed: true,
    };
    let session = Link::new(cable.open(way).unwrap()).begin().unwrap();
    run(
        session,
        plan,
        &WriteAuthorization::hardware(consent).unwrap(),
        After::Reboot,
        &mut |_| {},
    )
}

#[test]
#[ignore = "needs root and kernel modules"]
fn the_device_is_found_and_read() {
    for way in [Way::Bulk, Way::Serial] {
        let device = SimulatedDevice::new(Scenario::Success);
        let cable = Cable::plug(&device);
        assert_eq!(cable.usb.mode, UsbMode::Download);
        assert_eq!(cable.usb.speed, Some(UsbSpeed::High));
        assert_eq!(cable.usb.name.as_deref(), Some(PRODUCT));

        let mut link = Link::new(cable.open(way).unwrap());
        assert_eq!(link.kind(), TransportKind::Hardware);
        let info = link.device_info().unwrap();
        assert_eq!(info.get("MODEL"), Some(rustodin_simulator::MODEL));
        let mut session = link.begin().unwrap();
        let (pit, raw) = session.read_pit().unwrap();
        assert_eq!(pit.entries, partition_table().entries, "{way:?}");
        assert_eq!(raw.len(), 16 * 1024);
        assert_eq!(device.image_bytes(), 0);
        assert_eq!(device.violations(), Vec::<String>::new(), "{way:?}");
    }
}

#[test]
#[ignore = "needs root and kernel modules"]
fn a_whole_flash_arrives_intact() {
    let (_dir, plan) = firmware();
    // The same flash in memory says what each partition has to receive.
    let expected = SimulatedDevice::new(Scenario::Success).keep_data();
    let session = Link::new(Box::new(expected.connect())).begin().unwrap();
    let simulated = WriteAuthorization::simulated();
    run(session, &plan, &simulated, After::Reboot, &mut |_| {}).unwrap();

    for way in [Way::Bulk, Way::Serial] {
        let device = SimulatedDevice::new(Scenario::Success).keep_data();
        let cable = Cable::plug(&device);
        let summary = flash(&cable, way, &plan).unwrap();
        assert_eq!(summary.bytes, plan.total);
        assert!(summary.reboot_confirmed && device.rebooted());
        assert_eq!(device.violations(), Vec::<String>::new(), "{way:?}");
        assert!(device.written() == expected.written(), "{way:?}");
    }
}

#[test]
#[ignore = "needs root and kernel modules"]
fn a_pulled_cable_is_noticed_at_once() {
    let (_dir, plan) = firmware();
    for way in [Way::Bulk, Way::Serial] {
        let device = SimulatedDevice::new(Scenario::Disconnect).fail_after(12 * 1024 * 1024);
        let cable = Cable::plug(&device);
        let start = Instant::now();
        let error = flash(&cable, way, &plan).unwrap_err();
        assert_eq!(
            error.code,
            ErrorCode::FlashInterrupted,
            "{way:?}: {error:?}"
        );
        let DeviceCondition::WriteStarted { completed, current } = &error.condition else {
            panic!("{way:?}: {:?}", error.condition);
        };
        assert!(completed.contains(&"BOOTLOADER".to_owned()) && current.is_some());
        assert!(start.elapsed() < Duration::from_secs(20), "{way:?}");
        eventually("the device disappears", || {
            list().unwrap().samsung.is_empty().then_some(())
        });
        assert!(matches!(cable.open(Way::Bulk), Err(UsbError::Gone)));
    }
}

#[test]
#[ignore = "needs root and kernel modules"]
fn giving_up_on_an_answer_does_not_lose_the_next_one() {
    for way in [Way::Bulk, Way::Serial] {
        let cable = Cable::plug(&SimulatedDevice::new(Scenario::Success));
        let mut transport = cable.open(way).unwrap();
        let (start, limit) = (Instant::now(), Duration::from_millis(300));
        assert_eq!(transport.read(8, limit), Err(TransportError::Timeout));
        let waited = start.elapsed();
        assert!(
            waited >= limit && waited < Duration::from_secs(2),
            "{way:?} waited {waited:?}"
        );
        let second = Duration::from_secs(1);
        transport.write(wire::HELLO, second).unwrap();
        assert_eq!(transport.read(64, second).unwrap(), wire::HELLO_REPLY);
    }
}

#[test]
#[ignore = "needs root and kernel modules"]
fn two_programs_cannot_use_the_device_at_once() {
    let cable = Cable::plug(&SimulatedDevice::new(Scenario::Success));
    let first = cable.open(Way::Bulk).unwrap();
    let second = cable.open(Way::Bulk);
    assert!(matches!(second, Err(UsbError::Busy(_))), "{second:?}");
    drop(first);
    cable.open(Way::Bulk).unwrap();
}

/// The rule lets the user at the computer in and keeps `ModemManager` out.
#[test]
#[ignore = "needs root and kernel modules"]
fn the_udev_rule_applies_to_the_device() {
    if !Path::new("/etc/udev/rules.d/60-rustodin.rules").exists() {
        return;
    }
    let cable = Cable::plug(&SimulatedDevice::new(Scenario::Success));
    let file = format!("/dev/bus/usb/{}/{:03}", cable.usb.bus, cable.usb.address);
    assert!(fs::exists(&file).unwrap(), "{file}");
    let udevadm = |args: &[&str]| {
        let output = Command::new("udevadm").args(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    // Each event replaces what the last one left, so only the end counts.
    udevadm(&["settle", "--timeout=20"]);
    let text = udevadm(&["info", "--query=property", "--name", &file]);
    let has = |key: &str, value: &str| {
        text.lines()
            .any(|line| line.starts_with(key) && line.contains(value))
    };
    assert!(has("CURRENT_TAGS=", ":uaccess:"), "{text}");
    assert!(has("ID_MM_DEVICE_IGNORE=", "1"), "{text}");
}
