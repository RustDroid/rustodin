//! The small system inside a boot or a recovery image.
//!
//! A custom recovery has no signature that names a device, but its properties
//! do: the recovery itself reads them to refuse packages made for others. Only
//! those properties are read, and nothing is written to the disk.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Cursor, Read};

use flate2::read::MultiGzDecoder;
use lz4_flex::frame::FrameDecoder;
use lzma_rust2::{LzmaReader, XzReader};

use crate::avb::Fingerprint;
use crate::origin::is_known;

/// Covers the headers of every version.
const HEAD: usize = 4096;
const PAGE_SIZES: std::ops::RangeInclusive<u64> = 2048..=65536;
/// Compressed and decompressed bytes read before giving up.
const MAX_PACKED: u64 = 256 * 1024 * 1024;
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
const MAX_FILES: usize = 100_000;
const MAX_NAME: u64 = 4096;
const MAX_PROPERTIES: u64 = 1024 * 1024;
/// Memory that a compressed ramdisk may ask for. `xz -9` needs 65 MiB.
const MAX_MEMORY_KIB: u32 = 128 * 1024;

const PROPERTY_FILES: [&str; 3] = ["prop.default", "default.prop", "build.prop"];
const RECOVERY_PROGRAMS: [&str; 2] = ["sbin/recovery", "system/bin/recovery"];

/// What was found inside.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ramdisk {
    properties: BTreeMap<String, String>,
    /// It holds the program that a recovery is.
    pub has_recovery: bool,
}

impl Ramdisk {
    /// Reads an image from its beginning. `None` when it has no ramdisk that
    /// can be read. A damaged one gives what comes before the damage.
    #[must_use]
    pub fn read(mut image: impl Read) -> Option<Self> {
        let mut head = Vec::with_capacity(HEAD);
        (&mut image).take(HEAD as u64).read_to_end(&mut head).ok()?;
        let (start, len) = locate(&head)?;
        let mut image = Cursor::new(head).chain(image);
        skip(&mut image, start).ok()?;
        let packed = BufReader::with_capacity(256 * 1024, image.take(len.min(MAX_PACKED)));
        let mut found = Self::default();
        // The end may be damaged or in a format that is not known. What was
        // read until there still counts.
        let _ = found.walk(unpack(packed)?.take(MAX_UNPACKED));
        Some(found)
    }

    /// Codenames of the devices it is for. Those of known devices come alone,
    /// because generic parts of Android have names too.
    #[must_use]
    pub fn codenames(&self) -> Vec<String> {
        let mut devices: Vec<String> = Vec::new();
        let mut prints: Vec<String> = Vec::new();
        for (key, value) in &self.properties {
            let (list, name) = if key.ends_with("fingerprint") {
                let Some(print) = Fingerprint::parse(value) else {
                    continue;
                };
                (&mut prints, print.device)
            } else {
                (&mut devices, value.clone())
            };
            if !name.is_empty() && !list.contains(&name) {
                list.push(name);
            }
        }
        // Whoever makes a recovery often borrows the fingerprint of another
        // device, so it is asked last.
        for names in [&devices, &prints] {
            let known: Vec<String> = names.iter().filter(|n| is_known(n)).cloned().collect();
            if !known.is_empty() {
                return known;
            }
        }
        devices
    }

    /// Goes through a `cpio` archive, which is what a ramdisk is.
    fn walk(&mut self, mut system: impl Read) -> io::Result<()> {
        const HEADER: usize = 110;
        const REGULAR: u64 = 0o100_000;
        let mut header = [0u8; HEADER];
        for _ in 0..MAX_FILES {
            // Several archives may follow one another, with zeros in between.
            loop {
                system.read_exact(&mut header[..4])?;
                if header[..4] != [0; 4] {
                    break;
                }
            }
            system.read_exact(&mut header[4..])?;
            if !matches!(&header[..6], b"070701" | b"070702") {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let field = |index: usize| {
                let start = 6 + index * 8;
                std::str::from_utf8(&header[start..start + 8])
                    .ok()
                    .and_then(|text| u64::from_str_radix(text, 16).ok())
                    .ok_or(io::ErrorKind::InvalidData)
            };
            let (mode, size, name_len) = (field(1)?, field(6)?, field(11)?);
            if name_len > MAX_NAME {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut name = Vec::new();
            (&mut system).take(name_len).read_to_end(&mut name)?;
            skip(&mut system, padding(HEADER as u64 + name_len))?;
            let name = String::from_utf8_lossy(&name);
            let name = name.trim_end_matches('\0');
            let name = name.trim_start_matches("./").trim_start_matches('/');

            self.has_recovery |= RECOVERY_PROGRAMS.contains(&name);
            let base = name.rsplit('/').next().unwrap_or(name);
            let mut left = size;
            if mode & 0o170_000 == REGULAR
                && size <= MAX_PROPERTIES
                && PROPERTY_FILES.contains(&base)
            {
                let mut text = Vec::new();
                (&mut system).take(size).read_to_end(&mut text)?;
                self.learn(&String::from_utf8_lossy(&text));
                left = 0;
            }
            skip(&mut system, left + padding(size))?;
            if self.has_recovery && self.codenames().iter().any(|name| is_known(name)) {
                break;
            }
        }
        Ok(())
    }

    fn learn(&mut self, properties: &str) {
        for (key, value) in properties.lines().filter_map(|line| line.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            let device = key.starts_with("ro.product.") && key.ends_with("device");
            let print = key.starts_with("ro.") && key.ends_with("build.fingerprint");
            if (device || print || key == "ro.build.product")
                && value.chars().all(|c| c.is_ascii_graphic())
            {
                self.properties
                    .entry(key.to_owned())
                    .or_insert_with(|| value.to_owned());
            }
        }
    }
}

/// Start and length of the ramdisk, by the headers of AOSP (`bootimg.h` and
/// `vendor_boot_img_hdr`).
fn locate(head: &[u8]) -> Option<(u64, u64)> {
    let word = |at: usize| -> Option<u64> {
        let raw = head.get(at..at + 4)?.try_into().ok()?;
        Some(u64::from(u32::from_le_bytes(raw)))
    };
    let (page, before, kernel, len) = if head.starts_with(b"VNDRBOOT") {
        (word(12)?, word(2096)?, 0, word(24)?)
    } else if !head.starts_with(b"ANDROID!") {
        return None;
    } else if matches!(word(40)?, 3 | 4) {
        (4096, 4096, word(8)?, word(12)?)
    } else {
        let page = word(36)?;
        (page, page, word(8)?, word(16)?)
    };
    if !PAGE_SIZES.contains(&page) || !page.is_power_of_two() || len == 0 {
        return None;
    }
    let start = before.next_multiple_of(page) + kernel.next_multiple_of(page);
    Some((start, len))
}

fn unpack<'a>(mut packed: impl Read + 'a) -> Option<Box<dyn Read + 'a>> {
    let mut magic = [0u8; 6];
    packed.read_exact(&mut magic).ok()?;
    let packed = Cursor::new(magic).chain(packed);
    Some(match magic {
        [0x1F, 0x8B, ..] => Box::new(MultiGzDecoder::new(packed)),
        [0x02, 0x21, 0x4C, 0x18, ..] => Box::new(LegacyLz4::new(packed)),
        [0x04, 0x22, 0x4D, 0x18, ..] => Box::new(FrameDecoder::new(packed)),
        [0xFD, b'7', b'z', b'X', b'Z', 0] => {
            Box::new(XzReader::new_mem_limit(packed, true, MAX_MEMORY_KIB))
        }
        [0x5D, 0, 0, ..] => Box::new(LzmaReader::new_mem_limit(packed, MAX_MEMORY_KIB, None).ok()?),
        [b'0', b'7', b'0', b'7', b'0', _] => Box::new(packed),
        _ => return None,
    })
}

/// The LZ4 format that the kernel reads: a magic and blocks of up to 8 MiB,
/// each after its compressed length. The frames of `lz4_flex` are newer.
struct LegacyLz4<R> {
    inner: R,
    packed: Vec<u8>,
    block: Vec<u8>,
    at: usize,
    end: usize,
}

impl<R: Read> LegacyLz4<R> {
    const MAGIC: u32 = 0x184C_2102;
    const BLOCK: usize = 8 * 1024 * 1024;

    fn new(inner: R) -> Self {
        Self {
            inner,
            packed: Vec::new(),
            block: Vec::new(),
            at: 0,
            end: 0,
        }
    }

    /// Decodes the next block. `false` at the end.
    fn advance(&mut self) -> io::Result<bool> {
        let mut len = [0u8; 4];
        loop {
            match self.inner.read_exact(&mut len) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => return Err(e),
            }
            // Several files may follow one another.
            if u32::from_le_bytes(len) != Self::MAGIC {
                break;
            }
        }
        let len = u32::from_le_bytes(len) as usize;
        if len == 0 {
            return Ok(false);
        }
        if len > lz4_flex::block::get_maximum_output_size(Self::BLOCK) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.packed.resize(len, 0);
        self.inner.read_exact(&mut self.packed)?;
        self.block.resize(Self::BLOCK, 0);
        self.end = lz4_flex::block::decompress_into(&self.packed, &mut self.block)
            .map_err(io::Error::other)?;
        self.at = 0;
        Ok(true)
    }
}

impl<R: Read> Read for LegacyLz4<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.at == self.end {
            if !self.advance()? {
                return Ok(0);
            }
        }
        let len = buffer.len().min(self.end - self.at);
        buffer[..len].copy_from_slice(&self.block[self.at..self.at + len]);
        self.at += len;
        Ok(len)
    }
}

/// Files and names are filled up to a multiple of four.
const fn padding(len: u64) -> u64 {
    len.next_multiple_of(4) - len
}

fn skip(reader: &mut impl Read, len: u64) -> io::Result<()> {
    if io::copy(&mut reader.take(len), &mut io::sink())? == len {
        Ok(())
    } else {
        Err(io::ErrorKind::UnexpectedEof.into())
    }
}

/// Builds a recovery image for a device. For fixtures and tests.
#[must_use]
pub fn build_for_tests(properties: &str, recovery: bool) -> Vec<u8> {
    let mut files = vec![("prop.default", properties.as_bytes())];
    if recovery {
        files.push(("system/bin/recovery", b"\x7fELF".as_slice()));
    }
    image_for_tests(&archive_for_tests(&files))
}

fn archive_for_tests(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files.iter().copied().chain([("TRAILER!!!", &[][..])]) {
        let mut fields = [0usize; 13];
        fields[1] = 0o100_644;
        fields[6] = data.len();
        fields[11] = name.len() + 1;
        out.extend(b"070701");
        for field in fields {
            out.extend(format!("{field:08X}").bytes());
        }
        out.extend(name.bytes().chain([0]));
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// A boot image of version 2 around a ramdisk.
fn image_for_tests(ramdisk: &[u8]) -> Vec<u8> {
    const PAGE: usize = 2048;
    let kernel = [0xAA; 5000];
    let mut out = vec![0u8; PAGE];
    out[..8].copy_from_slice(b"ANDROID!");
    for (at, value) in [(8, kernel.len()), (16, ramdisk.len()), (36, PAGE), (40, 2)] {
        out[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
    }
    for part in [&kernel[..], ramdisk] {
        out.extend(part);
        out.resize(out.len().next_multiple_of(PAGE), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const PROPERTIES: &str = "# begin\nro.product.system.device=generic\n\
        ro.product.device=r8q\nro.product.model=SM-G780G\n\
        ro.build.fingerprint=google/redfin/redfin:11/RQ3A/1:user/release-keys\n";

    fn cpio() -> Vec<u8> {
        let recovery: &[u8] = b"\x7fELF";
        archive_for_tests(&[
            ("init", &[1; 777]),
            ("default.prop", PROPERTIES.as_bytes()),
            ("system/bin/recovery", recovery),
        ])
    }

    fn check(ramdisk: &[u8], what: &str) {
        let found = Ramdisk::read(&image_for_tests(ramdisk)[..]).unwrap();
        assert!(found.has_recovery, "{what}");
        assert_eq!(found.codenames(), ["r8q"], "{what}");
    }

    #[test]
    fn reads_the_device_through_every_compression() {
        let plain = cpio();
        check(&plain, "none");

        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(&plain).unwrap();
        check(&gzip.finish().unwrap(), "gzip");

        let mut frame = lz4_flex::frame::FrameEncoder::new(Vec::new());
        frame.write_all(&plain).unwrap();
        check(&frame.finish().unwrap(), "LZ4 frame");

        let block = lz4_flex::block::compress(&plain);
        let mut legacy = LegacyLz4::<&[u8]>::MAGIC.to_le_bytes().to_vec();
        legacy.extend((block.len() as u32).to_le_bytes());
        legacy.extend(&block);
        check(&legacy, "LZ4 of the kernel");

        let options = lzma_rust2::LzmaOptions::with_preset(1);
        let mut lzma = lzma_rust2::LzmaWriter::new_use_header(Vec::new(), &options, None).unwrap();
        lzma.write_all(&plain).unwrap();
        check(&lzma.finish().unwrap(), "LZMA");

        let options = lzma_rust2::XzOptions::with_preset(1);
        let mut xz = lzma_rust2::XzWriter::new(Vec::new(), options).unwrap();
        xz.write_all(&plain).unwrap();
        check(&xz.finish().unwrap(), "XZ");
    }

    #[test]
    fn archives_may_follow_one_another() {
        let first = archive_for_tests(&[("init", &[1; 5])]);
        let mut both = first.clone();
        both.resize(both.len().next_multiple_of(512), 0);
        both.extend(cpio());
        check(&both, "two archives");
    }

    #[test]
    fn the_layouts_of_android_are_known() {
        let mut head = vec![0u8; HEAD];
        let put = |head: &mut Vec<u8>, at: usize, value: u32| {
            head[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        head[..8].copy_from_slice(b"ANDROID!");
        put(&mut head, 40, 4);
        put(&mut head, 8, 5000);
        put(&mut head, 12, 300);
        assert_eq!(locate(&head), Some((4096 + 8192, 300)));

        head[..8].copy_from_slice(b"VNDRBOOT");
        put(&mut head, 12, 4096);
        put(&mut head, 24, 900);
        put(&mut head, 2096, 2128);
        assert_eq!(locate(&head), Some((4096, 900)));

        put(&mut head, 12, 3000);
        assert_eq!(locate(&head), None, "not the size of a page");
        assert_eq!(locate(b"ANDROID!"), None);
    }

    #[test]
    fn damaged_images_say_what_they_can() {
        let image = image_for_tests(&cpio());
        for len in 0..image.len() {
            let _ = Ramdisk::read(&image[..len]);
        }
        let mut wrong = cpio();
        let at = wrong.windows(6).rposition(|w| w == b"070701").unwrap();
        wrong[at] = b'x';
        check(&wrong, "damaged after the interesting part");
        assert!(Ramdisk::read(&image_for_tests(&[9; 600])[..]).is_none());
        assert!(Ramdisk::read(&b"PK\x03\x04"[..]).is_none());
    }

    #[test]
    fn the_fingerprint_is_asked_last() {
        let print = "samsung/r9qxxx/r9q:13/TP1A/G990BXXU5EWK1:user/release-keys";
        let read = |text: String| {
            let image = build_for_tests(&text, true);
            Ramdisk::read(&image[..]).unwrap().codenames()
        };
        let both = format!("ro.build.fingerprint={print}\nro.product.device=r8q\n");
        assert_eq!(read(both), ["r8q"]);
        let only = format!("ro.build.fingerprint={print}\nro.product.device=generic\n");
        assert_eq!(read(only), ["r9q"]);
        assert_eq!(read("ro.product.device=newphone\n".into()), ["newphone"]);
    }
}
