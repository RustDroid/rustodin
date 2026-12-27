#![allow(clippy::unwrap_used)]

use rustodin_core::{Lang, Sanitizer};
use rustodin_diagnostics::{ErrorCode, Stage};
use rustodin_logging::{
    Filter, Level, LogHub, LogView, Module, RecordBuilder, export_json, export_text,
};

fn info(text: &str) -> RecordBuilder {
    RecordBuilder::new(Level::Info, Module::App, text)
}

#[test]
fn secrets_never_reach_memory_or_disk() {
    let dir = tempfile::tempdir().unwrap();
    let hub = LogHub::new(Sanitizer::new());
    hub.hide("ce0718271a2b");
    let path = hub.open_session(dir.path()).unwrap();
    hub.write(
        info("{serial}")
            .arg("serial", "ce0718271a2b")
            .details("imei 356938035643809"),
    );
    let disk = std::fs::read_to_string(&path).unwrap();
    let memory = hub.view().records[0].line(Lang::EnUs, true);
    for text in [disk, memory] {
        assert!(
            !text.contains("ce0718271a2b") && !text.contains("356938035643809"),
            "{text}"
        );
    }
}

#[test]
fn a_session_can_be_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let hub = LogHub::default();
    hub.write(info("before the file"));
    let path = hub.open_session(dir.path()).unwrap();
    let op = hub.begin_operation();
    hub.set_device(Some("SM-S918B".into()));
    hub.write(
        RecordBuilder::new(Level::Error, Module::Flash, "failed")
            .code(ErrorCode::UsbDisconnected)
            .stage(Stage::Transfer),
    );
    // Simulates a crash in the middle of a line.
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"seq\":3,\"at\":");
    std::fs::write(&path, text).unwrap();

    let loaded = LogView::load(&path).unwrap();
    assert_eq!(loaded.records, hub.view().records);
    assert_eq!(loaded.records[1].op, op);
    assert_eq!(loaded.records[1].device.as_deref(), Some("SM-S918B"));
}

#[test]
fn filters_combine() {
    let hub = LogHub::default();
    hub.set_trace(true);
    for level in Level::ALL {
        hub.write(RecordBuilder::new(
            level,
            Module::Usb,
            format!("message {}", level.label()),
        ));
    }
    let count = |filter: &Filter| {
        hub.view()
            .records
            .iter()
            .filter(|r| filter.accepts(r, Lang::EnUs))
            .count()
    };
    assert_eq!(count(&Filter::default()), 5);
    assert_eq!(
        count(&Filter {
            technical: true,
            ..Filter::default()
        }),
        7
    );
    assert_eq!(
        count(&Filter {
            levels: vec![Level::Error],
            ..Filter::default()
        }),
        1
    );
    assert_eq!(
        count(&Filter {
            search: "warn".into(),
            ..Filter::default()
        }),
        1
    );
    assert_eq!(
        count(&Filter {
            device: Some("SM-X".into()),
            ..Filter::default()
        }),
        0
    );
}

#[test]
fn trace_is_off_by_default_and_memory_is_bounded() {
    let hub = LogHub::default();
    hub.write(RecordBuilder::new(Level::Trace, Module::Usb, "noise"));
    assert!(hub.view().records.is_empty());
    for i in 0..20_050 {
        hub.write(info(&i.to_string()));
    }
    let view = hub.view();
    assert_eq!(view.records.len(), 20_000);
    assert_eq!(view.records.last().unwrap().seq, 20_050);
    hub.clear();
    assert!(hub.view().records.is_empty());
}

#[test]
fn exports_are_readable() {
    let dir = tempfile::tempdir().unwrap();
    let hub = LogHub::default();
    hub.write(info("copied {n} files").arg("n", 3));
    let (txt, json) = (dir.path().join("a.txt"), dir.path().join("a.json"));
    export_text(&hub.view().records, Lang::EnUs, false, &txt).unwrap();
    export_json(&hub.view().records, Lang::EnUs, &json).unwrap();
    assert!(
        std::fs::read_to_string(txt)
            .unwrap()
            .contains("[INFO] copied 3 files")
    );
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(json).unwrap()).unwrap();
    assert_eq!(value[0]["message"], "copied 3 files");
}

#[test]
fn many_threads_can_write() {
    let hub = LogHub::default();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| (0..200).for_each(|_| hub.write(info("x"))));
        }
    });
    let records = hub.view().records;
    assert_eq!(records.len(), 1600);
    assert!(records.windows(2).all(|w| w[0].seq < w[1].seq));
}
