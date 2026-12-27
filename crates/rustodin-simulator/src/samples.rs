//! Generates a small, fictional firmware set.
//!
//! The images hold patterns, not software. They exist so that anyone can try
//! the whole flow without owning a firmware or a device.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use lz4_flex::frame::{FrameEncoder, FrameInfo};
use md5::{Digest, Md5};
use rustodin_core::format::hex;
use rustodin_firmware::avb;

use crate::{VERSION, partition_table};

const MIB: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleSet {
    pub bl: PathBuf,
    pub ap: PathBuf,
    pub cp: PathBuf,
    pub csc: PathBuf,
    pub home_csc: PathBuf,
}

impl SampleSet {
    #[must_use]
    pub fn all(&self) -> [&Path; 5] {
        [&self.bl, &self.ap, &self.cp, &self.csc, &self.home_csc]
    }

    /// The set a careful user would pick: `HOME_CSC` keeps user data.
    #[must_use]
    pub fn default_choice(&self) -> [&Path; 4] {
        [&self.bl, &self.ap, &self.cp, &self.home_csc]
    }
}

/// Writes the sample packages into `folder`. With `corrupt`, one byte of the AP
/// package is changed after its checksum was recorded.
pub fn write_samples(folder: &Path, corrupt: bool) -> io::Result<SampleSet> {
    fs::create_dir_all(folder)?;
    let tag = "MQB00000000_REV00_user_low_ship";
    let csc_version = VERSION.replacen("XXU", "OXM", 1);
    let path = |prefix: &str, version: &str, tail: &str| {
        folder.join(format!("{prefix}_{version}_{tag}{tail}.tar.md5"))
    };
    let set = SampleSet {
        bl: path("BL", VERSION, "_MULTI_CERT"),
        ap: path("AP", VERSION, "_MULTI_CERT_meta_OS14"),
        cp: path("CP", VERSION, ""),
        csc: path("CSC_OXM", &csc_version, "_MULTI_CERT"),
        home_csc: path("HOME_CSC_OXM", &csc_version, "_MULTI_CERT"),
    };
    package(
        &set.bl,
        &[
            ("sboot.bin.lz4", lz4(&signed(pattern(2 * MIB, 1)))?),
            ("param.bin.lz4", lz4(&pattern(MIB / 2, 2))?),
            ("cm.bin.lz4", lz4(&pattern(MIB / 4, 3))?),
            ("vbmeta.img.lz4", lz4(&vbmeta())?),
        ],
    )?;
    package(
        &set.ap,
        &[
            ("boot.img.lz4", lz4(&boot_image(4 * MIB))?),
            ("recovery.img.lz4", lz4(&boot_image(5 * MIB))?),
            ("super.img.lz4", lz4(&sparse_image(24 * MIB))?),
            ("vbmeta.img.lz4", lz4(&vbmeta())?),
        ],
    )?;
    package(&set.cp, &[("modem.bin.lz4", lz4(&pattern(6 * MIB, 4))?)])?;
    let csc = [
        ("cache.img.lz4", lz4(&sparse_image(MIB))?),
        ("omr.img.lz4", lz4(&sparse_image(3 * MIB))?),
    ];
    package(&set.home_csc, &csc)?;
    let mut full = csc.to_vec();
    full.push(("SIMDEV_EUR_OPEN.pit", partition_table().to_bytes()));
    package(&set.csc, &full)?;
    if corrupt {
        flip_byte(&set.ap)?;
    }
    Ok(set)
}

/// Changes one byte in the middle of the file.
fn flip_byte(path: &Path) -> io::Result<()> {
    let mut data = fs::read(path)?;
    let middle = data.len() / 2;
    data[middle] ^= 0xFF;
    fs::write(path, data)
}

fn package(path: &Path, files: &[(&str, Vec<u8>)]) -> io::Result<()> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in files {
        let mut header = tar::Header::new_ustar();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_700_000_000);
        builder.append_data(&mut header, name, data.as_slice())?;
    }
    let data = builder.into_inner()?;
    let digest = hex(&Md5::digest(&data));
    let name = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("sample.tar");
    let mut file = File::create(path)?;
    file.write_all(&data)?;
    writeln!(file, "{digest}  {name}")
}

fn lz4(data: &[u8]) -> io::Result<Vec<u8>> {
    let info = FrameInfo::new().content_size(Some(data.len() as u64));
    let mut encoder = FrameEncoder::with_frame_info(info, Vec::new());
    encoder.write_all(data)?;
    encoder.finish().map_err(io::Error::other)
}

/// Repeatable bytes that do not compress to nothing.
fn pattern(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend(state.to_le_bytes());
    }
    out.truncate(len);
    out
}

fn put(data: &mut [u8], at: usize, text: &str) {
    data[at..at + text.len()].copy_from_slice(text.as_bytes());
}

/// Appends a signer block with the descriptive fields and no signature.
fn signed(mut data: Vec<u8>) -> Vec<u8> {
    let at = data.len();
    data.resize(at + 512, 0);
    put(&mut data, at, "SignerVer02");
    put(&mut data, at + 16, "00000000");
    put(&mut data, at + 32, VERSION);
    put(&mut data, at + 64, "20231115120000");
    put(&mut data, at + 80, crate::MODEL);
    put(&mut data, at + 144, "usr");
    data
}

fn boot_image(len: usize) -> Vec<u8> {
    let mut data = pattern(len, len as u64);
    data[..4096].fill(0);
    put(&mut data, 0, "ANDROID!");
    let os_version: u32 = (14 << 14) << 11 | (23 << 4 | 11);
    data[16..20].copy_from_slice(&os_version.to_le_bytes());
    data[40..44].copy_from_slice(&4u32.to_le_bytes());
    signed(data)
}

fn vbmeta() -> Vec<u8> {
    let fingerprint =
        format!("rustodin/simdevxx/simdev:14/UP1A.000000.000/{VERSION}:user/release-keys");
    avb::build_for_tests(&[
        ("com.android.build.system.os_version", "14"),
        ("com.android.build.system.security_patch", "2023-11-01"),
        ("com.android.build.system.fingerprint", &fingerprint),
    ])
}

/// A coherent sparse image: one data chunk followed by a hole.
fn sparse_image(len: usize) -> Vec<u8> {
    const BLOCK: usize = 4096;
    let blocks = (len / BLOCK) as u32;
    let mut out = Vec::with_capacity(len + 64);
    out.extend(rustodin_firmware::sparse::MAGIC.to_le_bytes());
    for value in [1u16, 0, 28, 12] {
        out.extend(value.to_le_bytes());
    }
    for value in [BLOCK as u32, blocks + 8, 2, 0] {
        out.extend(value.to_le_bytes());
    }
    let mut chunk = |kind: u16, count: u32, body: &[u8]| {
        out.extend(kind.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend((12 + body.len() as u32).to_le_bytes());
        out.extend(body);
    };
    chunk(
        0xCAC1,
        blocks,
        &pattern(blocks as usize * BLOCK, len as u64),
    );
    chunk(0xCAC3, 8, &[]);
    out
}
