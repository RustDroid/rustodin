#![allow(clippy::unwrap_used)]

use chrono::Local;
use rustodin_core::{FirmwareKind, Lang};
use rustodin_storage::{
    HistoryEntry, Library, LibraryEntry, Operation, OperationResult, Paths, Settings, Storage,
    Theme,
};

fn storage() -> (tempfile::TempDir, Storage) {
    let dir = tempfile::tempdir().unwrap();
    let storage = Storage::new(Paths::at(dir.path().join("data")));
    (dir, storage)
}

#[test]
fn a_first_run_has_safe_defaults() {
    let (_dir, storage) = storage();
    let (settings, error) = storage.settings();
    assert!(error.is_none());
    assert!(
        !settings.hardware_flash,
        "writing to real devices must be opt-in"
    );
    assert!(settings.hide_identifiers);
    assert!(!settings.advanced);
}

#[test]
fn settings_survive_a_restart() {
    let (_dir, storage) = storage();
    let settings = Settings {
        language: Some(Lang::PtBr),
        theme: Theme::Dark,
        scale: 1.25,
        ..Settings::default()
    };
    storage.save_settings(&settings).unwrap();
    assert_eq!(storage.settings().0, settings);
}

#[test]
fn a_damaged_file_is_kept_and_reported() {
    let (_dir, storage) = storage();
    std::fs::create_dir_all(&storage.paths().root).unwrap();
    std::fs::write(storage.paths().settings(), "{ not json").unwrap();
    let (settings, error) = storage.settings();
    assert_eq!(settings, Settings::default());
    assert!(error.is_some());
    let backup = storage.paths().settings().with_extension("damaged.json");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "{ not json");
}

#[test]
fn hand_edited_values_are_brought_into_range() {
    let (_dir, storage) = storage();
    std::fs::create_dir_all(&storage.paths().root).unwrap();
    std::fs::write(
        storage.paths().settings(),
        r#"{"scale": 900.0, "from_the_future": 1}"#,
    )
    .unwrap();
    let (settings, error) = storage.settings();
    assert!(error.is_none());
    assert!(settings.scale <= 2.0);
}

#[test]
fn history_is_newest_first_and_survives_bad_lines() {
    let (_dir, storage) = storage();
    let entry = |bytes| HistoryEntry {
        at: Local::now(),
        operation: Operation::DryRun,
        result: OperationResult::Success,
        model: Some("SM-S918B".into()),
        firmware: None,
        files: vec![("AP".into(), "AP.tar.md5".into())],
        bytes,
        seconds: 1,
        code: None,
        unrecognized: false,
    };
    storage.record(&entry(1)).unwrap();
    let mut text = std::fs::read_to_string(storage.paths().history()).unwrap();
    text.push_str("garbage\n");
    std::fs::write(storage.paths().history(), text).unwrap();
    storage.record(&entry(2)).unwrap();
    let sizes: Vec<u64> = storage.history().iter().map(|e| e.bytes).collect();
    assert_eq!(sizes, [2, 1]);
    storage.clear_history().unwrap();
    storage.clear_history().unwrap();
    assert!(storage.history().is_empty());
}

#[test]
fn the_library_keeps_favorites() {
    let (_dir, storage) = storage();
    let entry = |name: &str, len| LibraryEntry {
        path: name.into(),
        kind: FirmwareKind::Ap,
        len,
        model: None,
        version: None,
        android: None,
        security_patch: None,
        verified: len == 1,
        favorite: false,
        seen: Local::now(),
    };
    let mut library = Library::default();
    library.remember(entry("a", 1));
    library.remember(entry("b", 2));
    library.toggle_favorite("a".as_ref());
    library.remember(LibraryEntry {
        verified: false,
        ..entry("a", 1)
    });
    assert!(library.sorted()[0].favorite && library.sorted()[0].verified);
    library.remember(entry("a", 5));
    assert!(
        !library.sorted()[0].verified,
        "different bytes need a new check"
    );
    storage.save_library(&library).unwrap();
    assert_eq!(storage.library().0, library);
    library.forget("a".as_ref());
    assert_eq!(library.entries.len(), 1);
}

#[test]
fn only_one_program_uses_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let first = Storage::new(Paths::at(dir.path().join("data")));
    let second = first.clone();
    let lock = first.lock_device().unwrap();
    assert!(second.lock_device().is_none());
    drop(lock);
    assert!(second.lock_device().is_some());
}
