//! The program as a user runs it. Only the simulator is ever written to.

#![allow(clippy::unwrap_used)]

#[path = "../../rustodin-app/tests/phone/mod.rs"]
mod phone;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rustodin_firmware::{avb, ramdisk};

fn program(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rustodin-cli"));
    command
        .env("RUSTODIN_HOME", home.join("data"))
        .args(["--lang", "en-US"]);
    command
}

fn cli(home: &Path, args: &[&str]) -> Output {
    program(home).args(args).output().unwrap()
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
    let confirmed = ["--experimental-hardware", "--confirm", "SM-S918B"];
    let output = cli(
        home.path(),
        &[&["flash", folder.as_str()][..], &confirmed].concat(),
    );
    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        said.contains("No device in Download Mode was found"),
        "{said}"
    );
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

/// With a stand-in for a Galaxy S20 FE (r8q) that answers through ADB.
#[test]
fn one_file_for_another_phone_stops_the_whole_command() {
    let home = tempfile::tempdir().unwrap();
    let (address, phone) = phone::listen(phone::Phone {
        state: "device",
        ..phone::Phone::default()
    });
    let run = |command: &str, files: &[&PathBuf]| {
        let mut program = program(home.path());
        program.env("ANDROID_ADB_SERVER_PORT", address.port().to_string());
        program.arg(command).args(files);
        if command == "flash" {
            program.args(["--experimental-hardware", "--confirm", "SM-G780G"]);
        }
        let output = program.output().unwrap();
        let said = text(&output) + &String::from_utf8_lossy(&output.stderr);
        (output.status.code(), said)
    };
    let save = |name: &str, data: &[u8]| {
        let path = home.path().join(name);
        std::fs::write(&path, data).unwrap();
        path
    };
    let recovery = |name: &str, codename: &str| {
        let property = format!("ro.product.device={codename}\n");
        save(name, &ramdisk::build_for_tests(&property, true))
    };
    let right = recovery("right.img", "r8q");
    let again = recovery("again.img", "r8q");
    let other = recovery("OrangeFox.img", "r9q");
    let named = save("vbmeta-r9q.img", &avb::build_for_tests(&[]));
    let broken = save("AP_broken.tar.md5", &[0; 4096]);

    for command in ["dry-run", "flash"] {
        for files in [vec![&other], vec![&right, &other], vec![&broken, &other]] {
            let (code, said) = run(command, &files);
            assert_eq!(code, Some(3), "{command} {files:?}: {said}");
            assert!(said.contains("FW-014"), "{command} {files:?}: {said}");
        }
        let (code, said) = run(command, &[&right, &broken]);
        assert_eq!(code, Some(1), "{command}: {said}");
        let (code, said) = run(command, &[&right, &again]);
        assert_eq!(code, Some(1), "{command}: {said}");
        assert!(said.contains("again.img would be left out"), "{said}");
    }

    // A name that is about another phone stops only what would write.
    let doubt = "vbmeta-r9q.img: the name is about";
    for files in [vec![&named], vec![&right, &named]] {
        let (code, said) = run("flash", &files);
        assert_eq!(code, Some(3), "{files:?}: {said}");
        assert!(said.contains(doubt), "{files:?}: {said}");
    }
    let (code, said) = run("dry-run", &[&named]);
    assert!(code != Some(3) && said.contains(doubt), "{code:?} {said}");
    // It is loaded after the others, and goes along with the recovery.
    let (code, said) = run("dry-run", &[&right, &named]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("Images read to the end and checked: 2"),
        "{said}"
    );

    let requests = phone::lock(&phone).requests.clone();
    assert!(!requests.iter().any(|r| r.starts_with("reboot:")));
}

#[test]
fn a_recovery_and_its_vbmeta_are_written_together() {
    let home = tempfile::tempdir().unwrap();
    let save = |name: &str, data: &[u8]| {
        let path = home.path().join(name);
        std::fs::write(&path, data).unwrap();
        path.display().to_string()
    };
    let image = ramdisk::build_for_tests("", true);
    let recovery = save("OrangeFox.img", &image);
    let vbmeta = save("vbmeta.img", &avb::build_for_tests(&[]));
    let flash = |files: &[&str]| {
        let scenario = ["--simulate", "unlocked-bootloader"];
        let output = cli(
            home.path(),
            &[&["flash"][..], files, &scenario[..]].concat(),
        );
        let said = text(&output) + &String::from_utf8_lossy(&output.stderr);
        (output.status.code(), said)
    };
    let (code, said) = flash(&[&recovery, &vbmeta]);
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("RECOVERY, VBMETA"), "{said}");

    // Half of a file, as an interrupted download leaves it.
    let half = save("half.img", &image[..image.len() / 2]);
    let (code, said) = flash(&[&half]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("FW-008") && !said.contains("PASS"), "{said}");

    // Nobody can tell where this one goes.
    let mut package = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_ustar();
    header.set_size(image.len() as u64);
    package
        .append_data(&mut header, "OrangeFox/recovery.img", image.as_slice())
        .unwrap();
    let folder = save("folder.tar", &package.into_inner().unwrap());
    let (code, said) = flash(&[&folder]);
    assert_eq!(code, Some(1), "{said}");
    let expected = "which partition folder.tar is for";
    assert!(
        said.contains(expected) && said.contains("OrangeFox/recovery.img"),
        "{said}"
    );
}

#[test]
fn a_report_tells_about_the_last_operation() {
    let home = tempfile::tempdir().unwrap();
    let folder = samples(home.path(), false);
    let failed = cli(home.path(), &["flash", &folder, "--simulate", "disconnect"]);
    assert_eq!(failed.status.code(), Some(1));
    // Something that does no work comes between them.
    cli(home.path(), &["guide"]);
    let file = home.path().join("report.txt").display().to_string();
    assert!(cli(home.path(), &["report", &file]).status.success());
    let report = std::fs::read_to_string(&file).unwrap();
    for part in [
        "FAIL Simulated flash",
        "FLASH-006",
        "Partition table read",
        "AP: AP_",
    ] {
        assert!(report.contains(part), "{part} in {report}");
    }
    assert!(!report.contains(" 0 B "), "{report}");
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
