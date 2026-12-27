//! The checksum line at the end of a `.tar.md5` file.
//!
//! After the last TAR block Samsung appends the output of `md5sum`:
//! 32 hexadecimal digits, two spaces, the original name and a line feed. The
//! digest covers everything before that line.
//!
//! A match shows that the file arrived intact. It does **not** show who made
//! it: anyone can recompute an MD5.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::{FirmwareError, Integrity, Job, hash::md5_prefix};

const TAIL: u64 = 1024;
const DIGEST: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub md5: String,
    pub name: String,
    /// Bytes covered by the digest.
    pub covered: u64,
}

/// Reads the checksum line, if the file has one.
pub fn read(path: &Path) -> Result<Option<Footer>, FirmwareError> {
    let mut file = File::open(path).map_err(FirmwareError::io(path))?;
    let len = file.metadata().map_err(FirmwareError::io(path))?.len();
    let start = len.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start))
        .map_err(FirmwareError::io(path))?;
    let mut tail = Vec::new();
    file.take(TAIL)
        .read_to_end(&mut tail)
        .map_err(FirmwareError::io(path))?;
    Ok(parse(&tail).map(|(at, md5, name)| Footer {
        md5,
        name,
        covered: start + at as u64,
    }))
}

fn parse(tail: &[u8]) -> Option<(usize, String, String)> {
    let end = tail.iter().rposition(|b| !matches!(b, b'\n' | b'\r'))? + 1;
    let text = &tail[..end];
    // The digest starts right after TAR padding, so scan for the last place
    // where 32 hex digits are followed by the md5sum separator.
    let at = (0..text.len().checked_sub(DIGEST + 2)?).rev().find(|&i| {
        text[i..i + DIGEST].iter().all(u8::is_ascii_hexdigit)
            && text[i + DIGEST] == b' '
            && matches!(text[i + DIGEST + 1], b' ' | b'*')
            && (i == 0 || !text[i - 1].is_ascii_hexdigit())
    })?;
    let md5 = String::from_utf8_lossy(&text[at..at + DIGEST]).to_ascii_lowercase();
    let name = String::from_utf8_lossy(&text[at + DIGEST + 2..]);
    let printable = !name.is_empty() && name.chars().all(|c| !c.is_control());
    printable.then(|| (at, md5, name.into_owned()))
}

/// Recomputes the digest and compares it with the checksum line.
pub fn verify(path: &Path, job: Job<'_>) -> Result<Integrity, FirmwareError> {
    let Some(footer) = read(path)? else {
        return Ok(Integrity::NoChecksum);
    };
    let actual = md5_prefix(path, footer.covered, job)?;
    Ok(if actual == footer.md5 {
        Integrity::Verified { md5: actual }
    } else {
        Integrity::Mismatch {
            expected: footer.md5,
            actual,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(content: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("AP.tar.md5");
        std::fs::write(&path, content).unwrap();
        (dir, path)
    }

    fn package(body: &[u8]) -> Vec<u8> {
        use md5::{Digest, Md5};
        let digest = rustodin_core::format::hex(&Md5::digest(body));
        let mut all = body.to_vec();
        all.extend(format!("{digest}  AP_S918BXXU3BWK5.tar\n").bytes());
        all
    }

    #[test]
    fn verifies_an_intact_file() {
        let (_dir, path) = write(&package(&[0u8; 5000]));
        let footer = read(&path).unwrap().unwrap();
        assert_eq!(
            (footer.covered, footer.name.as_str()),
            (5000, "AP_S918BXXU3BWK5.tar")
        );
        assert!(matches!(
            verify(&path, Job::quiet()).unwrap(),
            Integrity::Verified { .. }
        ));
    }

    #[test]
    fn detects_one_flipped_bit() {
        let mut data = package(&[0u8; 5000]);
        data[2500] ^= 1;
        let (_dir, path) = write(&data);
        assert!(matches!(
            verify(&path, Job::quiet()).unwrap(),
            Integrity::Mismatch { .. }
        ));
    }

    #[test]
    fn a_plain_tar_has_no_checksum() {
        let (_dir, path) = write(&[0u8; 2048]);
        assert_eq!(verify(&path, Job::quiet()).unwrap(), Integrity::NoChecksum);
        let (_dir, path) = write(b"");
        assert_eq!(verify(&path, Job::quiet()).unwrap(), Integrity::NoChecksum);
    }

    #[test]
    fn a_body_ending_in_hex_does_not_shift_the_digest() {
        let mut body = vec![0u8; 512];
        body.extend(b"abc\0");
        let (_dir, path) = write(&package(&body));
        assert!(matches!(
            verify(&path, Job::quiet()).unwrap(),
            Integrity::Verified { .. }
        ));
    }
}
