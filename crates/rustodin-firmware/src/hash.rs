//! SHA-256 and MD5 of files.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use md5::Md5;
use rustodin_core::format::hex;
use sha2::{Digest, Sha256};

use crate::{FirmwareError, Job, limits::BLOCK};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    pub md5: String,
    pub sha256: String,
    pub len: u64,
}

/// Computes both hashes in one pass.
pub fn hash_file(path: &Path, job: Job<'_>) -> Result<Hashes, FirmwareError> {
    let mut file = File::open(path).map_err(FirmwareError::io(path))?;
    let total = file.metadata().map_err(FirmwareError::io(path))?.len();
    let (mut md5, mut sha256) = (Md5::new(), Sha256::new());
    let mut buffer = vec![0u8; BLOCK];
    let mut done = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(FirmwareError::io(path))?;
        if read == 0 {
            break;
        }
        md5.update(&buffer[..read]);
        sha256.update(&buffer[..read]);
        done += read as u64;
        job.step(done, total)?;
    }
    Ok(Hashes {
        md5: hex(&md5.finalize()),
        sha256: hex(&sha256.finalize()),
        len: done,
    })
}

/// MD5 of the first `len` bytes of a file.
pub(crate) fn md5_prefix(path: &Path, len: u64, job: Job<'_>) -> Result<String, FirmwareError> {
    let mut file = File::open(path).map_err(FirmwareError::io(path))?;
    let mut md5 = Md5::new();
    let mut buffer = vec![0u8; BLOCK];
    let mut done = 0u64;
    while done < len {
        let want = usize::try_from(len - done).unwrap_or(BLOCK).min(BLOCK);
        let read = file
            .read(&mut buffer[..want])
            .map_err(FirmwareError::io(path))?;
        if read == 0 {
            break;
        }
        md5.update(&buffer[..read]);
        done += read as u64;
        job.step(done, len)?;
    }
    Ok(hex(&md5.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_published_vectors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("abc");
        std::fs::write(&path, b"abc").unwrap();
        let hashes = hash_file(&path, Job::quiet()).unwrap();
        assert_eq!(hashes.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hashes.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            md5_prefix(&path, 0, Job::quiet()).unwrap(),
            "d41d8cd98f00b204e9800998ecf8427e"
        );
    }
}
