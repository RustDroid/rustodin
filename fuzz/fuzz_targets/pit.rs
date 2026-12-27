//! Partition tables come from the device and from files.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustodin_pit::{Pit, SignerInfo};

fuzz_target!(|data: &[u8]| {
    let _ = SignerInfo::find(data);
    if let Ok(pit) = Pit::parse(data) {
        for entry in &pit.entries {
            let _ = entry.capacity_upper_bound(pit.version);
        }
        assert!(pit.differences(&pit).is_empty());
        // Whatever is understood must survive being written and read again.
        let again = Pit::parse(&pit.to_bytes()).expect("own output");
        assert_eq!(again.entries.len(), pit.entries.len());
    }
});
