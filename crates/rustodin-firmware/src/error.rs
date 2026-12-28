use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum FirmwareError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{0}: format not recognized")]
    Unrecognized(PathBuf),
    #[error("{0}: not a package for a recovery")]
    NotPackage(PathBuf),
    #[error("{path}: damaged archive: {reason}")]
    Archive { path: PathBuf, reason: String },
    #[error("unsafe name inside the archive: {0:?}")]
    UnsafeName(String),
    #[error("limit exceeded: {0}")]
    Limit(String),
    #[error("{image}: invalid LZ4 data: {reason}")]
    Lz4 { image: String, reason: String },
    #[error("{image}: invalid sparse image: {reason}")]
    Sparse { image: String, reason: String },
    #[error("{image}: ends early, {expected} bytes expected, {found} found")]
    Short {
        image: String,
        expected: u64,
        found: u64,
    },
    #[error("invalid PIT: {0}")]
    Pit(#[from] rustodin_pit::PitError),
    #[error("not enough disk space: {needed} bytes needed, {available} available")]
    Space { needed: u64, available: u64 },
    #[error("the archive is encrypted")]
    Encrypted,
    #[error("the file changed after it was analyzed: {0}")]
    Changed(PathBuf),
    #[error("cancelled")]
    Cancelled,
}

impl FirmwareError {
    pub(crate) fn io(path: &Path) -> impl FnOnce(io::Error) -> Self + '_ {
        move |source| Self::Io {
            path: path.to_owned(),
            source,
        }
    }

    pub(crate) fn archive(path: &Path, reason: impl ToString) -> Self {
        Self::Archive {
            path: path.to_owned(),
            reason: reason.to_string(),
        }
    }
}
