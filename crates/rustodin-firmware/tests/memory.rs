//! Memory must not grow with the firmware.
//!
//! Alone in its file, because Linux reports the peak of the whole process.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};

use lz4_flex::frame::FrameEncoder;
use rustodin_firmware::reader::check_image;
use rustodin_firmware::{Job, Package, hash};

const MIB: u64 = 1024 * 1024;

fn peak() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmHWM:")).unwrap();
    let kib: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kib * 1024
}

fn header(name: &str, size: u64) -> tar::Header {
    let mut header = tar::Header::new_ustar();
    header.set_path(name).unwrap();
    header.set_size(size);
    header.set_mode(0o644);
    header.set_cksum();
    header
}

#[test]
fn reading_a_large_package_uses_little_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("AP_large.tar");
    let mut file = File::create(&path).unwrap();
    // One plain image, which is a hole on the disk, and one that expands.
    let plain = 512 * MIB;
    file.write_all(header("super.img", plain).as_bytes())
        .unwrap();
    file.seek(SeekFrom::Start(512 + plain)).unwrap();
    let mut encoder = FrameEncoder::new(Vec::new());
    let block = vec![0u8; MIB as usize];
    for _ in 0..256 {
        encoder.write_all(&block).unwrap();
    }
    let packed = encoder.finish().unwrap();
    file.write_all(header("vendor.img.lz4", packed.len() as u64).as_bytes())
        .unwrap();
    file.write_all(&packed).unwrap();
    file.write_all(&vec![
        0;
        packed.len().next_multiple_of(512) - packed.len()
            + 1024
    ])
    .unwrap();
    drop((file, block, packed));

    let before = peak();
    let package = Package::analyze(&path, Job::quiet()).unwrap();
    let expanded: u64 = package
        .images
        .iter()
        .map(|image| check_image(&path, image, Job::quiet()).unwrap())
        .sum();
    hash::hash_file(&path, Job::quiet()).unwrap();
    assert_eq!(expanded, plain + 256 * MIB);

    let used = peak() - before;
    assert!(
        used < 32 * MIB,
        "768 MiB of firmware took {} MiB",
        used / MIB
    );
}
