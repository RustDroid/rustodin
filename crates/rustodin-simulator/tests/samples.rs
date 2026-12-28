//! The generated firmware must be read exactly as real packages would be.

#![allow(clippy::unwrap_used)]

use rustodin_core::{Confidence, FirmwareFact, FirmwareKind, Slot, Source};
use rustodin_firmware::reader::check_image;
use rustodin_firmware::set::{FirmwareSet, Placed};
use rustodin_firmware::{Format, Integrity, Job, Package, scan};
use rustodin_simulator::{MODEL, VERSION, write_samples};

#[test]
fn samples_are_recognized_by_content() {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), false).unwrap();
    let (found, closed) = scan::find(dir.path(), Job::quiet()).unwrap();
    assert!(closed.is_empty());
    assert_eq!(found.len(), 5);

    let ap = Package::analyze(&samples.ap, Job::quiet()).unwrap();
    assert_eq!(ap.kind.value, FirmwareKind::Ap);
    assert!(matches!(ap.integrity, Integrity::Verified { .. }));
    assert_eq!(ap.images.len(), 4);
    assert_eq!(
        ap.images
            .iter()
            .find(|i| i.name == "super.img.lz4")
            .unwrap()
            .content,
        Format::Sparse
    );
    for image in ap.flashable() {
        let len = check_image(&ap.path, image, Job::quiet()).unwrap();
        assert_eq!(Some(len), image.image_len, "{}", image.name);
    }

    let version = ap.version.as_ref().unwrap();
    assert_eq!(
        (version.value.raw.as_str(), version.confidence),
        (VERSION, Confidence::High)
    );
    let fact = |f| ap.fact(f).map(|s| s.value.as_str());
    assert_eq!(fact(FirmwareFact::Model), Some(MODEL));
    assert_eq!(fact(FirmwareFact::AndroidVersion), Some("14"));
    assert_eq!(fact(FirmwareFact::SecurityPatch), Some("2023-11-01"));
    assert_eq!(fact(FirmwareFact::BootloaderRevision), Some("3"));
    assert_eq!(fact(FirmwareFact::BuildDate), Some("2023-11-15"));
    assert_eq!(fact(FirmwareFact::Codename), Some("simdev"));
}

#[test]
fn metadata_does_not_depend_on_the_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), false).unwrap();
    let renamed = dir.path().join("download (1).bin.tar");
    std::fs::rename(&samples.bl, &renamed).unwrap();
    let bl = Package::inspect(&renamed).unwrap();
    assert_eq!(bl.kind.value, FirmwareKind::Bl);
    let version = bl.version.unwrap();
    assert_eq!(version.value.raw, VERSION);
    assert_ne!(version.source, Source::FileName);
}

#[test]
fn home_csc_wins_and_the_pit_is_only_for_reference() {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), false).unwrap();
    let mut set = FirmwareSet::new();
    let mut placed = Vec::new();
    for path in samples.all() {
        placed.push(set.place(Package::inspect(path).unwrap()));
    }
    assert_eq!(placed.last(), Some(&Placed::Slot(Slot::Csc)));
    assert_eq!(set.slots[&Slot::Csc].kind.value, FirmwareKind::HomeCsc);
    assert_eq!(set.duplicates.len(), 1);
    assert!(!set.erases_data());
    let (_, pit) = set.pit.as_ref().unwrap();
    assert_eq!(pit.entries.len(), 12);

    let csc = Package::inspect(&samples.csc).unwrap();
    assert!(
        csc.images
            .iter()
            .any(|i| i.name.ends_with(".pit") && !i.flashable)
    );
    set.assign(Slot::Csc, csc);
    assert!(set.erases_data());
}

#[test]
fn one_damaged_byte_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), true).unwrap();
    let ap = Package::analyze(&samples.ap, Job::quiet()).unwrap();
    assert!(matches!(ap.integrity, Integrity::Mismatch { .. }));
}
