//! What a device or an ADB server may answer.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustodin_adb::{parse_battery, parse_properties, parse_storage};
use rustodin_protocol::DownloadInfo;

fuzz_target!(|data: &[u8]| {
    let _ = DownloadInfo::parse(data);
    let text = String::from_utf8_lossy(data);
    let _ = parse_properties(&text);
    let _ = parse_battery(&text);
    let _ = parse_storage(&text);
});
