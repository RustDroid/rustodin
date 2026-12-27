//! Image headers read from inside the packages.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustodin_firmware::boot::BootInfo;
use rustodin_firmware::sparse::{self, SparseHeader};
use rustodin_firmware::{Format, avb, classify, lz4};

fuzz_target!(|data: &[u8]| {
    let _ = Format::of(data);
    let _ = BootInfo::parse(data);
    let _ = SparseHeader::parse(data).map(|h| h.expanded_len());
    let _ = sparse::validate(&mut &*data);
    let _ = lz4::content_size(data);
    let _ = avb::footer(data);
    let _ = avb::properties(data);
    if let Ok(name) = std::str::from_utf8(data) {
        let _ = classify::classify(name, &[name]);
        let _ = classify::csc_code(name);
    }
});
