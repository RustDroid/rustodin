//! Ending the program in the middle of a write would leave a phone that may not
//! start. Signals go to a whole process, so each case runs in one of its own.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

use rustodin_app::{App, Event, FlashOptions, protect_writes};
use rustodin_core::AppState;
use rustodin_logging::LogHub;
use rustodin_simulator::{Scenario, SimulatedDevice, write_samples};
use rustodin_storage::{Paths, Storage};

/// The program that the other test ends. It writes for about two seconds.
#[test]
#[ignore = "started by the test below"]
fn child() {
    protect_writes(|| println!("held")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(&dir.path().join("fw"), false).unwrap();
    let sink = |event: Event| {
        if matches!(event, Event::Changed(snapshot) if snapshot.state == AppState::Flashing) {
            println!("writing");
        }
    };
    let storage = Storage::new(Paths::at(dir.path().join("data")));
    let mut app = App::new(storage, LogHub::default(), Box::new(sink));
    let device = SimulatedDevice::new(Scenario::Success).paced(20 * 1024 * 1024);
    app.enter_simulator(Scenario::Success, device);
    app.load(&samples.default_choice().map(std::path::Path::to_path_buf));
    println!("loaded");
    if std::env::var_os("ONLY_LOAD").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(30));
        return;
    }
    let report = app.flash(FlashOptions {
        auto_reboot: true,
        confirmed: true,
        accept_unrecognized: false,
    });
    println!("finished {}", report.unwrap().success);
}

/// Sends the signals once the child printed `moment`. Returns what it printed
/// afterwards and the signal that ended it.
fn interrupt(moment: &str, signals: &[&str], only_load: bool) -> (String, Option<i32>) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--ignored", "--exact", "child", "--nocapture"])
        .stdout(Stdio::piped());
    if only_load {
        command.env("ONLY_LOAD", "1");
    }
    let mut child = command.spawn().unwrap();
    let mut said = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains(moment) {
        line.clear();
        assert_ne!(said.read_line(&mut line).unwrap(), 0, "it never got there");
    }
    for signal in signals {
        let id = child.id().to_string();
        let sent = Command::new("kill").args(["-s", signal, &id]).status();
        assert!(sent.unwrap().success());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let mut rest = String::new();
    said.read_to_string(&mut rest).unwrap();
    (rest, child.wait().unwrap().signal())
}

#[test]
fn a_write_goes_on_to_the_end() {
    let (said, ended_by) = interrupt("writing", &["INT", "TERM", "HUP", "TSTP"], false);
    assert_eq!(ended_by, None, "{said}");
    assert!(said.contains("finished true"), "{said}");
    assert_eq!(said.matches("held").count(), 4, "{said}");
}

#[test]
fn before_a_write_the_program_stops_at_once() {
    for (signal, number) in [("INT", 2), ("TERM", 15), ("HUP", 1)] {
        let (said, ended_by) = interrupt("loaded", &[signal], true);
        assert_eq!(ended_by, Some(number), "{signal}: {said}");
    }
}
