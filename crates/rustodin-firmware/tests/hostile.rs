//! Packages that are damaged, dishonest or simply enormous.

#![allow(clippy::unwrap_used)]

use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use lz4_flex::frame::{FrameEncoder, FrameInfo};
use rustodin_firmware::reader::check_image;
use rustodin_firmware::{
    Compression, FirmwareError, Job, Package, avb, hash, ramdisk, scan, zipped,
};
use tempfile::TempDir;

fn header(name: &str, size: u64) -> tar::Header {
    let mut header = tar::Header::new_ustar();
    // Written directly, because the safe setter refuses hostile names.
    header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
    header.set_size(size);
    header.set_mode(0o644);
    header.set_cksum();
    header
}

fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files {
        out.extend(header(name, data.len() as u64).as_bytes());
        out.extend(*data);
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out.resize(out.len() + 1024, 0);
    out
}

fn lz4(data: &[u8], claimed: Option<u64>) -> Vec<u8> {
    let mut encoder =
        FrameEncoder::with_frame_info(FrameInfo::new().content_size(claimed), Vec::new());
    encoder.write_all(data).unwrap();
    // Without this, a single-block frame records its size on its own.
    encoder.flush().unwrap();
    encoder.finish().unwrap()
}

fn save(dir: &TempDir, name: &str, data: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, data).unwrap();
    path
}

fn inspect(data: &[u8]) -> Result<Package, FirmwareError> {
    let dir = tempfile::tempdir().unwrap();
    Package::inspect(&save(&dir, "AP_test.tar", data))
}

#[test]
fn names_that_escape_the_archive_are_refused() {
    for name in [
        "../boot.img",
        "/etc/passwd",
        "a/../../b",
        "C:\\boot.img",
        "boot\n.img",
        "a//b",
    ] {
        assert!(
            matches!(
                inspect(&tar(&[(name, b"x")])),
                Err(FirmwareError::UnsafeName(_))
            ),
            "{name}"
        );
    }
}

#[test]
fn links_are_refused() {
    let mut link = header("boot.img", 0);
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_link_name("/etc/passwd").unwrap();
    link.set_cksum();
    let mut data = link.as_bytes().to_vec();
    data.resize(2048, 0);
    assert!(matches!(inspect(&data), Err(FirmwareError::UnsafeName(_))));
}

#[test]
fn a_truncated_archive_is_not_accepted() {
    let mut data = tar(&[("boot.img", &[7; 4096])]);
    data.truncate(2000);
    assert!(inspect(&data).is_err());
}

/// An interrupted download leaves a file that begins like a good one.
#[test]
fn an_image_cut_in_the_middle_is_not_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let recovery = ramdisk::build_for_tests("ro.product.device=r8q\n", true);
    let vbmeta = avb::build_for_tests(&[("com.android.build.system.os_version", "14")]);
    for (name, whole) in [("recovery.img", recovery), ("vbmeta.img", vbmeta)] {
        assert!(Package::inspect(&save(&dir, name, &whole)).is_ok());
        // The padding at the end may be missing.
        for len in [whole.len() / 2, 300, 100] {
            let cut = &whole[..len.min(whole.len() - 8)];
            let short = |found: Result<Package, _>| match found {
                Err(FirmwareError::Short {
                    expected, found, ..
                }) => expected <= whole.len() as u64 && found == cut.len() as u64,
                _ => false,
            };
            assert!(
                short(Package::inspect(&save(&dir, name, cut))),
                "{name} {len}"
            );
            assert!(
                short(inspect(&tar(&[(name, cut)]))),
                "{name} {len} in a TAR"
            );
            // The file says how long it is only after it is decoded.
            let packed = tar(&[(&format!("{name}.lz4"), &lz4(cut, None))]);
            let path = save(&dir, "AP_packed.tar", &packed);
            let package = Package::inspect(&path).unwrap();
            assert_eq!(package.images[0].image_len, None);
            let checked = check_image(&path, &package.images[0], Job::quiet());
            assert!(
                matches!(checked, Err(FirmwareError::Short { .. })),
                "{name} {len}"
            );
        }
    }
}

#[test]
fn repeated_names_are_refused() {
    let data = tar(&[("boot.img", b"one"), ("boot.img", b"two")]);
    assert!(matches!(inspect(&data), Err(FirmwareError::Archive { .. })));
}

#[test]
fn thousands_of_entries_hit_the_limit() {
    let names: Vec<String> = (0..5000).map(|i| format!("f{i}")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
    assert!(matches!(
        inspect(&tar(&files)),
        Err(FirmwareError::Limit(_))
    ));
}

#[test]
fn lz4_that_lies_about_its_size_is_caught() {
    let dir = tempfile::tempdir().unwrap();
    let mut honest = lz4(&[7; 300_000], Some(300_000));
    let good = save(&dir, "good.tar", &tar(&[("boot.img.lz4", &honest)]));
    let package = Package::inspect(&good).unwrap();
    assert_eq!(
        check_image(&good, &package.images[0], Job::quiet()).unwrap(),
        300_000
    );

    // Declares fewer bytes than it holds. The header checksum is made to match
    // so that only the size check can notice.
    honest[6..14].copy_from_slice(&100u64.to_le_bytes());
    for checksum in 0..=u8::MAX {
        honest[14] = checksum;
        let path = save(&dir, "bad.tar", &tar(&[("boot.img.lz4", &honest)]));
        let package = Package::inspect(&path).unwrap();
        assert!(check_image(&path, &package.images[0], Job::quiet()).is_err());
    }
}

#[test]
fn an_absurd_declared_size_is_refused_before_decoding() {
    let mut data = lz4(b"x", Some(1));
    data[6..14].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(matches!(
        inspect(&tar(&[("super.img.lz4", &data)])),
        Err(FirmwareError::Limit(_))
    ));
}

#[test]
fn damaged_lz4_data_never_passes() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..200_000u32)
        .flat_map(|i| i.wrapping_mul(i).to_le_bytes())
        .collect();
    let good = lz4(&body, Some(body.len() as u64));
    for cut in [20, 1000, good.len() - 5] {
        let path = save(&dir, "cut.tar", &tar(&[("boot.img.lz4", &good[..cut])]));
        let package = Package::inspect(&path).unwrap();
        assert!(
            check_image(&path, &package.images[0], Job::quiet()).is_err(),
            "cut at {cut}"
        );
    }
}

#[test]
fn concatenated_lz4_frames_are_read_to_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let mut data = lz4(&[1; 70_000], None);
    data.extend(lz4(&[2; 80_000], None));
    let path = save(&dir, "two.tar", &tar(&[("boot.img.lz4", &data)]));
    let package = Package::inspect(&path).unwrap();
    assert_eq!(package.images[0].compression, Compression::Lz4);
    assert_eq!(package.images[0].image_len, None);
    assert_eq!(
        check_image(&path, &package.images[0], Job::quiet()).unwrap(),
        150_000
    );
}

#[test]
fn a_second_frame_beyond_the_recorded_size_is_not_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut data = lz4(&[1; 70_000], Some(70_000));
    data.extend(lz4(&[2; 80_000], Some(80_000)));
    let path = save(&dir, "two.tar", &tar(&[("boot.img.lz4", &data)]));
    let package = Package::inspect(&path).unwrap();
    assert!(check_image(&path, &package.images[0], Job::quiet()).is_err());
}

#[test]
fn ordinary_files_are_not_firmware() {
    let dir = tempfile::tempdir().unwrap();
    for (name, data) in [
        ("notes.txt", &b"hello"[..]),
        ("empty.tar", b""),
        ("photo.zip", b"PK\x03\x04"),
    ] {
        let path = save(&dir, name, data);
        assert!(Package::inspect(&path).is_err(), "{name}");
    }
    assert!(Package::inspect(dir.path()).is_err());
    assert_eq!(
        scan::find(dir.path(), Job::quiet()).unwrap(),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn a_file_edited_after_analysis_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(&dir, "AP.tar", &tar(&[("boot.img", b"original")]));
    let package = Package::inspect(&path).unwrap();
    package.ensure_unchanged().unwrap();
    File::options()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"more")
        .unwrap();
    assert!(matches!(
        package.ensure_unchanged(),
        Err(FirmwareError::Changed(_))
    ));
}

#[test]
fn hashing_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(&dir, "big", &vec![0; 5 * 1024 * 1024]);
    let cancel = AtomicBool::new(false);
    let report = |_: u64, _: u64| cancel.store(true, Ordering::Relaxed);
    let result = hash::hash_file(&path, Job::new(&report, &cancel));
    assert!(matches!(result, Err(FirmwareError::Cancelled)));
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn a_zip_is_extracted_flat_and_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let ap = tar(&[("boot.img", &[3; 9000])]);
    let path = save(
        &dir,
        "firmware.zip",
        &zip(&[("fw/AP_x.tar.md5", &ap), ("fw/readme.txt", b"hi")]),
    );
    assert_eq!(zipped::members(&path).unwrap().len(), 1);
    let out = dir.path().join("out");
    let files = zipped::extract(&path, &out, Job::quiet()).unwrap();
    assert_eq!(files, [out.join("AP_x.tar.md5")]);
    assert_eq!(fs::read(&files[0]).unwrap(), ap);
    assert_eq!(
        fs::read_dir(&out).unwrap().count(),
        1,
        "no temporary file may remain"
    );
    // A second extraction reuses the file; a different one is never replaced.
    zipped::extract(&path, &out, Job::quiet()).unwrap();
    fs::write(&files[0], b"mine").unwrap();
    assert!(zipped::extract(&path, &out, Job::quiet()).is_err());
    assert_eq!(fs::read(&files[0]).unwrap(), b"mine");
}

#[test]
fn a_zip_with_escaping_names_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(&dir, "evil.zip", &zip(&[("../../AP_x.tar.md5", b"x")]));
    let out = dir.path().join("out");
    assert!(zipped::extract(&path, &out, Job::quiet()).is_err());
    assert!(!dir.path().join("AP_x.tar.md5").exists());
}

/// Sparse files make this cheap on Unix. Windows would write every zero.
#[cfg(unix)]
#[test]
fn archives_beyond_four_gigabytes_work() {
    use rustodin_firmware::ImageReader;
    use std::io::{Read, Seek, SeekFrom};
    const BIG: u64 = 5 * 1024 * 1024 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("AP_big.tar");
    let mut file = File::create(&path).unwrap();
    file.write_all(header("super.img", BIG).as_bytes()).unwrap();
    file.seek(SeekFrom::Start(512 + BIG)).unwrap();
    file.write_all(&tar(&[("boot.img", b"after the hole")]))
        .unwrap();
    drop(file);

    let package = Package::inspect(&path).unwrap();
    assert_eq!(package.images[0].image_len, Some(BIG));
    assert_eq!(package.images[1].offset, BIG + 1024);
    let mut last = Vec::new();
    let mut reader = ImageReader::open(&path, &package.images[1]).unwrap();
    reader.read_to_end(&mut last).unwrap();
    assert_eq!(last, b"after the hole");
}

#[test]
fn mutated_archives_never_panic() {
    let dir = tempfile::tempdir().unwrap();
    let image = lz4(&[5; 5000], Some(5000));
    let good = tar(&[
        ("boot.img.lz4", &image),
        ("meta-data/fota.zip", b"PK"),
        ("x.pit", &[0x76, 0x98, 0x34, 0x12]),
    ]);
    let mut seed = 0x1234_5678_9ABC_DEF1u64;
    for round in 0..1500 {
        let mut data = good.clone();
        for _ in 0..=round % 4 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let at = seed as usize % data.len();
            data[at] = (seed >> 32) as u8;
        }
        let path = save(&dir, "m.tar", &data);
        if let Ok(package) = Package::inspect(&path) {
            for image in &package.images {
                let _ = check_image(&path, image, Job::quiet());
            }
        }
    }
}
