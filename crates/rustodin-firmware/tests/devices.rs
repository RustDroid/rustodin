//! Files for one phone, looked at with another phone in hand.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;

use rustodin_core::{
    Confidence, ConnectionMode, DeviceFact, DeviceProfile, FirmwareFact, FirmwareKind, Source,
};
use rustodin_firmware::avb::build_for_tests as vbmeta;
use rustodin_firmware::ramdisk::build_for_tests as recovery;
use rustodin_firmware::{Fit, Package, Target};
use tempfile::TempDir;

const S20_FE: &str = "ro.product.device=r8q\nro.product.system.device=generic\n";
const PRINT: &str = "samsung/r8qxx/r8q:13/TP1A.220624.014/G780GXXU5EWK1:user/release-keys";

fn phone(model: &str, codename: &str) -> Target {
    let mut profile = DeviceProfile::new(ConnectionMode::Download);
    let facts = [(DeviceFact::Model, model), (DeviceFact::Codename, codename)];
    for (fact, value) in facts.into_iter().filter(|(_, value)| !value.is_empty()) {
        profile.set(fact, value, Source::AdbProperty, Confidence::High);
    }
    Target::of(&profile).unwrap()
}

fn s20_fe() -> Target {
    phone("SM-G780G", "r8q")
}

fn s21_fe() -> Target {
    // The model alone is enough: the list knows its codename.
    phone("SM-G990B", "")
}

fn open(dir: &TempDir, name: &str, data: &[u8]) -> Package {
    let path: PathBuf = dir.path().join(name);
    fs::write(&path, data).unwrap();
    Package::inspect(&path).unwrap()
}

fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in files {
        let mut header = tar::Header::new_ustar();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap()
}

#[test]
fn a_custom_recovery_says_whose_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let image = recovery(S20_FE, true);
    for (name, data) in [
        // The contents tell the partition when the name does not.
        ("OrangeFox-R11.1_4-Unofficial.img", image.clone()),
        ("recovery.img", image.clone()),
        ("twrp.tar", tar(&[("recovery.img", &image)])),
    ] {
        let package = open(&dir, name, &data);
        assert_eq!(package.kind.value, FirmwareKind::Recovery, "{name}");
        assert_eq!(package.images[0].name, "recovery.img", "{name}");
        assert_eq!(package.fit(&s20_fe()), Fit::Matches, "{name}");
        assert_eq!(package.fit(&s21_fe()), Fit::OtherDevice, "{name}");
        assert_eq!(package.fact(FirmwareFact::Codename).unwrap().value, "r8q");
        // Another phone with the same codename is fine for a custom image.
        assert_eq!(package.fit(&phone("SM-G781B", "")), Fit::Matches);
    }
}

#[test]
fn a_vbmeta_says_whose_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let image = vbmeta(&[("com.android.build.system.fingerprint", PRINT)]);
    for name in ["vbmeta (1).img", "vbmeta_disabled.img"] {
        let package = open(&dir, name, &image);
        assert_eq!(package.kind.value, FirmwareKind::Vbmeta, "{name}");
        assert_eq!(package.images[0].name, "vbmeta.img");
        assert_eq!(package.fit(&s20_fe()), Fit::Matches);
        assert_eq!(package.fit(&s21_fe()), Fit::OtherDevice);
        let made_for = package.origin.made_for(Some(&s21_fe()));
        assert_eq!(made_for, "Galaxy S20 FE (r8q)");
    }
    // An empty one says nothing, and then only the name is left.
    let empty = vbmeta(&[]);
    let package = open(&dir, "vbmeta.img", &empty);
    assert_eq!(package.fit(&s21_fe()), Fit::Unknown);
    let package = open(&dir, "vbmeta-r8q.img", &empty);
    assert_eq!(package.fit(&s20_fe()), Fit::Named);
    assert_eq!(package.fit(&s21_fe()), Fit::Doubtful);
}

#[test]
fn stock_firmware_says_it_in_every_part() {
    let dir = tempfile::tempdir().unwrap();
    let table = vbmeta(&[("com.android.build.system.fingerprint", PRINT)]);
    let version = "G780GXXU5EWK1";
    let ap = open(
        &dir,
        &format!("AP_{version}_MULTI_CERT.tar"),
        &tar(&[("super.img", &[1; 600]), ("vbmeta.img", &table)]),
    );
    assert_eq!(ap.fit(&s20_fe()), Fit::Matches);
    assert_eq!(ap.fit(&s21_fe()), Fit::OtherDevice);
    // One design, two model numbers: stock firmware is not interchangeable.
    assert_eq!(ap.fit(&phone("SM-G781B", "r8q")), Fit::OtherVariant);

    // A CSC package holds only the partition table with the codename.
    let csc = open(
        &dir,
        "renamed.tar",
        &tar(&[("cache.img", &[1; 600]), ("R8Q_EUR_OPENX.pit", &[0; 64])]),
    );
    assert_eq!(csc.fit(&s20_fe()), Fit::Matches);
    assert_eq!(csc.fit(&s21_fe()), Fit::OtherDevice);

    // HOME_CSC has nothing inside, so its name is all there is.
    let home = open(
        &dir,
        "HOME_CSC_OXM_G780GOXM5EWK1_MULTI_CERT.tar",
        &tar(&[("cache.img", &[1; 600])]),
    );
    assert_eq!(home.fit(&s20_fe()), Fit::Named);
    assert_eq!(home.fit(&s21_fe()), Fit::Doubtful);
    assert!(home.origin.relates_to(&ap.origin));
}

#[test]
fn a_patched_firmware_is_wrong_if_one_image_is() {
    let dir = tempfile::tempdir().unwrap();
    let table = vbmeta(&[("com.android.build.system.fingerprint", PRINT)]);
    let other = recovery("ro.product.device=r9q\n", true);
    let ap = open(
        &dir,
        "AP_patched.tar",
        &tar(&[("recovery.img", &other), ("vbmeta.img", &table)]),
    );
    for phone in [s20_fe(), s21_fe()] {
        assert_eq!(ap.fit(&phone), Fit::OtherDevice, "{}", phone.text());
    }
    assert_eq!(ap.origin.place(Some(&s20_fe())), "recovery.img");
    assert_eq!(ap.origin.place(Some(&s21_fe())), "vbmeta.img");
}

#[test]
fn a_boot_image_is_not_taken_for_a_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let image = recovery(S20_FE, false);
    let package = open(&dir, "kernel-r8q.img", &image);
    assert_eq!(package.kind.value, FirmwareKind::Image);
    assert_eq!(package.fit(&s21_fe()), Fit::OtherDevice);
    let with_recovery = recovery(S20_FE, true);
    let package = open(&dir, "boot-twrp.img", &with_recovery);
    assert_eq!(package.kind.value, FirmwareKind::Image);
}
