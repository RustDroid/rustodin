//! Opens arbitrary bytes as a firmware package, exactly as a dropped file.
#![no_main]

use std::io::Write;

use libfuzzer_sys::fuzz_target;
use rustodin_firmware::{Job, Package, reader, zipped};

fuzz_target!(|data: &[u8]| {
    let mut file = tempfile::Builder::new().suffix(".tar.md5").tempfile().expect("temporary file");
    file.write_all(data).expect("write");
    let job = Job::quiet();
    let _ = zipped::members(file.path());
    if let Ok(package) = Package::analyze(file.path(), job) {
        for image in package.flashable() {
            let _ = reader::check_image(file.path(), image, job);
        }
    }
});
