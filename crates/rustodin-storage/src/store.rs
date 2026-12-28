use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustodin_diagnostics::{Coded, ErrorCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{HistoryEntry, Library, Paths, Settings};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("{path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("{path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path}: {reason}; the old file was kept as {backup}")]
    Damaged {
        path: PathBuf,
        reason: String,
        backup: PathBuf,
    },
}

impl Coded for StorageError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Write { .. } => ErrorCode::CfgWrite,
            Self::Read { .. } | Self::Damaged { .. } => ErrorCode::CfgRead,
        }
    }
}

/// Held while a physical device is in use. The system releases it when the
/// program ends for any reason, so a crash never leaves it behind.
#[derive(Debug)]
pub struct DeviceLock {
    _file: Option<File>,
}

#[derive(Debug, Clone)]
pub struct Storage {
    paths: Paths,
}

const HISTORY_LIMIT: usize = 1000;

impl Storage {
    #[must_use]
    pub const fn new(paths: Paths) -> Self {
        Self { paths }
    }

    #[must_use]
    pub const fn paths(&self) -> &Paths {
        &self.paths
    }

    /// Always returns usable settings. The error, if any, is worth showing.
    #[must_use]
    pub fn settings(&self) -> (Settings, Option<StorageError>) {
        let (settings, error) = load::<Settings>(&self.paths.settings());
        (settings.sane(), error)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        save(&self.paths.settings(), settings)
    }

    #[must_use]
    pub fn library(&self) -> (Library, Option<StorageError>) {
        load(&self.paths.library())
    }

    pub fn save_library(&self, library: &Library) -> Result<(), StorageError> {
        save(&self.paths.library(), library)
    }

    /// Most recent first. Unreadable lines are skipped.
    #[must_use]
    pub fn history(&self) -> Vec<HistoryEntry> {
        let Ok(file) = File::open(self.paths.history()) else {
            return Vec::new();
        };
        let mut entries: Vec<HistoryEntry> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
            .collect();
        entries.reverse();
        entries.truncate(HISTORY_LIMIT);
        entries
    }

    pub fn record(&self, entry: &HistoryEntry) -> Result<(), StorageError> {
        let path = self.paths.history();
        let append = || -> io::Result<()> {
            fs::create_dir_all(&self.paths.root)?;
            let mut line = serde_json::to_string(entry)?;
            line.push('\n');
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)?
                .write_all(line.as_bytes())
        };
        append().map_err(|source| StorageError::Write {
            path: path.clone(),
            source,
        })
    }

    pub fn clear_history(&self) -> Result<(), StorageError> {
        let path = self.paths.history();
        match fs::remove_file(&path) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => {
                Err(StorageError::Write { path, source })
            }
            _ => Ok(()),
        }
    }

    /// Takes the lock, or returns `None` if another Rustodin has it.
    ///
    /// Without a writable folder there is no lock. The operating system still
    /// refuses a second program on the same USB interface.
    #[must_use]
    pub fn lock_device(&self) -> Option<DeviceLock> {
        let open = || {
            fs::create_dir_all(&self.paths.root)?;
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(self.paths.device_lock())
        };
        let Ok(file) = open() else {
            return Some(DeviceLock { _file: None });
        };
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => None,
            Ok(()) | Err(TryLockError::Error(_)) => Some(DeviceLock { _file: Some(file) }),
        }
    }

    /// Remembers that a session was opened with the device at `location`.
    ///
    /// A device takes one session for each visit to Download Mode. Another
    /// Rustodin process has to know that before it says anything to it.
    pub fn mark_session(&self, location: &str) {
        let _ = fs::create_dir_all(&self.paths.root);
        // Without the mark, the worst case is a question with no answer.
        let _ = fs::write(self.paths.last_session(), location);
    }

    /// Whether [`Self::mark_session`] was called for the device at `location`.
    #[must_use]
    pub fn had_session(&self, location: &str) -> bool {
        const FORGOTTEN: Duration = Duration::from_secs(12 * 60 * 60);
        let path = self.paths.last_session();
        let recent = fs::metadata(&path)
            .and_then(|data| data.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < FORGOTTEN));
        recent && fs::read_to_string(path).is_ok_and(|marked| marked == location)
    }

    /// The device left Download Mode, so its next visit starts from zero.
    pub fn forget_session(&self) {
        let _ = fs::remove_file(self.paths.last_session());
    }

    /// Session logs, most recent first.
    #[must_use]
    pub fn log_sessions(&self) -> Vec<PathBuf> {
        let Ok(folder) = fs::read_dir(self.paths.logs()) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = folder
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
            .collect();
        files.sort();
        files.reverse();
        files
    }
}

fn load<T: Default + DeserializeOwned>(path: &Path) -> (T, Option<StorageError>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return (T::default(), None),
        Err(source) => {
            return (
                T::default(),
                Some(StorageError::Read {
                    path: path.to_owned(),
                    source,
                }),
            );
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => (value, None),
        Err(error) => {
            // The next save would overwrite the user's file, so keep a copy.
            let backup = path.with_extension("damaged.json");
            let _ = fs::copy(path, &backup);
            let damaged = StorageError::Damaged {
                path: path.to_owned(),
                reason: error.to_string(),
                backup,
            };
            (T::default(), Some(damaged))
        }
    }
}

/// Writes a temporary file and renames it, so a crash never leaves half a file.
fn save(path: &Path, value: &impl Serialize) -> Result<(), StorageError> {
    let write = || -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let partial = path.with_extension("json.partial");
        let mut file = File::create(&partial)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        fs::rename(&partial, path)
    };
    write().map_err(|source| StorageError::Write {
        path: path.to_owned(),
        source,
    })
}
