//! The read-only steps of `docs/compatibility`, as a user runs them, with the
//! simulated device on the USB bus of Linux.
//!
//! See `docs/development/testing.md` for how to run it.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use rustodin_simulator::usbip::SERIAL;
use rustodin_simulator::{MODEL, Scenario, SimulatedDevice, partition_table};

fn cli(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustodin-cli"))
        .env("RUSTODIN_HOME", home.join("data"))
        .args(["--lang", "en-US"])
        .args(args)
        .output()
        .unwrap()
}

/// The emulated device and nothing else.
fn alone() -> bool {
    let found = rustodin_usb::list().unwrap().samsung;
    assert!(
        found.iter().all(|d| d.serial.as_deref() == Some(SERIAL)),
        "disconnect every Samsung device before running this test"
    );
    found.len() == 1
}

#[test]
#[ignore = "needs root and kernel modules"]
fn a_device_is_identified_read_and_reported() {
    let home = tempfile::tempdir().unwrap();
    assert!(!alone());
    let device = SimulatedDevice::new(Scenario::Success);
    let plugged = device.plug().unwrap();
    let start = Instant::now();
    while !alone() {
        assert!(start.elapsed() < Duration::from_secs(10), "never appeared");
        thread::sleep(Duration::from_millis(50));
    }

    let output = cli(home.path(), &["devices", "--query", "--json"]);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["device"]["mode"], "download", "{value:#}");
    assert_eq!(value["device"]["facts"]["model"]["value"], MODEL);

    // Without the experimental flag nothing is ever written, whatever the files.
    let folder = home.path().join("fw").display().to_string();
    assert!(cli(home.path(), &["samples", &folder]).status.success());
    assert!(!cli(home.path(), &["flash", &folder]).status.success());

    let file = home.path().join("device.pit");
    let output = cli(home.path(), &["pit", "--output", file.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    for entry in partition_table().entries {
        assert!(text.contains(&entry.name), "{} in {text}", entry.name);
    }
    let saved = rustodin_pit::Pit::parse(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved.entries, partition_table().entries);

    let file = home.path().join("report.txt");
    assert!(
        cli(home.path(), &["report", file.to_str().unwrap()])
            .status
            .success()
    );
    let report = std::fs::read_to_string(&file).unwrap();
    assert!(report.contains("Download Mode"), "{report}");
    assert!(!report.contains(SERIAL), "{report}");

    assert_eq!(device.image_bytes(), 0);
    assert_eq!(device.violations(), Vec::<String>::new());
    drop(plugged);
}
