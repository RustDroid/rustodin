//! The program as a user runs it. Only the simulator is ever written to.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::{Command, Output};

fn cli(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustodin-cli"))
        .env("RUSTODIN_HOME", home.join("data"))
        .args(["--lang", "en-US"])
        .args(args)
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn samples(home: &Path, corrupt: bool) -> String {
    let folder = home.join("fw").display().to_string();
    let mut args = vec!["samples", &folder];
    if corrupt {
        args.push("--corrupt");
    }
    assert!(cli(home, &args).status.success());
    folder
}

#[test]
fn analysis_dry_run_and_simulated_flash() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), false);

    let output = cli(
        home.path(),
        &["analyze", &folder, "--simulate", "success", "--json"],
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{value:#}");
    assert_eq!(value["files"].as_array().unwrap().len(), 4);

    let (report, comparison) = (home.path().join("a.txt"), home.path().join("b.txt"));
    let output = cli(
        home.path(),
        &[
            "analyze",
            &folder,
            "--simulate",
            "--save-report",
            report.to_str().unwrap(),
            "--save-comparison",
            comparison.to_str().unwrap(),
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    assert!(read(&report).starts_with("Compatibility report"));
    assert!(read(&comparison).starts_with("Comparison"));

    let output = cli(home.path(), &["dry-run", &folder, "--simulate", "success"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output).contains("PASS: "), "{}", text(&output));

    let output = cli(home.path(), &["flash", &folder, "--simulate", "success"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output).contains("BOOTLOADER"));

    let output = cli(home.path(), &["history", "--json"]);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value.as_array().unwrap().len(), 2);
}

#[test]
fn exit_codes_tell_scripts_what_happened() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), false);
    let code = |args: &[&str]| cli(home.path(), args).status.code();
    assert_eq!(
        code(&["analyze", &folder, "--simulate", "incompatible-firmware"]),
        Some(3)
    );
    assert_eq!(
        code(&["flash", &folder, "--simulate", "incompatible-firmware"]),
        Some(3)
    );
    assert_eq!(
        code(&["flash", &folder, "--simulate", "disconnect"]),
        Some(1)
    );
    assert_eq!(code(&["analyze", "/no/such/file"]), Some(1));
    assert_eq!(
        code(&["flash", &folder, "--experimental-hardware"]),
        Some(2)
    );
    // Nothing is connected to the test machine.
    assert_eq!(code(&["flash", &folder]), Some(1));
}

#[test]
fn nothing_is_written_when_a_file_would_be_left_out() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), false);
    let ap = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("AP_"))
        .unwrap();
    let copy = home.path().join("AP_copy.tar.md5");
    std::fs::copy(&ap, &copy).unwrap();
    for command in ["flash", "dry-run"] {
        for other in ["/no/such/file", copy.to_str().unwrap()] {
            let output = cli(home.path(), &[command, &folder, other, "--simulate"]);
            assert_eq!(output.status.code(), Some(1), "{command} {other}");
            assert!(!text(&output).contains("PASS"), "{}", text(&output));
        }
    }

    // The slot goes to the first file, so the AP inside the folder is left out.
    let folder = Path::new(&folder);
    let output = cli(
        home.path(),
        &[
            "flash",
            copy.to_str().unwrap(),
            folder.to_str().unwrap(),
            "--simulate",
        ],
    );
    assert_eq!(output.status.code(), Some(1));

    // The same file with another spelling is not a second file.
    let again = folder.join("..").join("fw").join(ap.file_name().unwrap());
    let output = cli(
        home.path(),
        &[
            "flash",
            folder.to_str().unwrap(),
            again.to_str().unwrap(),
            "--simulate",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));

    // A package that lost its beginning still counts as one.
    std::fs::write(&ap, [0; 4096]).unwrap();
    let output = cli(
        home.path(),
        &["flash", folder.to_str().unwrap(), "--simulate"],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(!text(&output).contains("PASS"), "{}", text(&output));
}

#[test]
fn a_failure_is_explained() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), true);
    let output = cli(home.path(), &["flash", &folder, "--simulate", "success"]);
    assert_ne!(output.status.code(), Some(0));
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        errors.contains("FW-003") && errors.contains("guide corrupted-firmware"),
        "{errors}"
    );
}

#[test]
fn reading_commands_work_offline() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), false);
    let ap = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("AP_"))
        .unwrap();
    let ap = ap.to_str().unwrap();
    let output = cli(home.path(), &["inspect", ap, "--check"]);
    assert!(output.status.success());
    assert!(text(&output).contains("super.img.lz4"));
    assert!(text(&cli(home.path(), &["hash", ap])).contains("SHA-256"));
    assert!(text(&cli(home.path(), &["explain", "fw-boot-002"])).contains("FW-BOOT-002"));
    assert!(text(&cli(home.path(), &["guide"])).contains("csc-home-csc"));
    assert!(text(&cli(home.path(), &["guide", "download-mode"])).contains("Volume Up"));
    assert!(!cli(home.path(), &["explain", "nope"]).status.success());
}
