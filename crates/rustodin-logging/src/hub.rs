//! Collects records from every thread.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::Local;
use rustodin_core::Sanitizer;

use crate::{Level, LogRecord, RecordBuilder};

/// Records kept in memory. Older ones remain in the session file.
const CAPACITY: usize = 20_000;

/// A handle to the shared log. Cloning it is cheap.
#[derive(Debug, Clone)]
pub struct LogHub {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Debug)]
struct Inner {
    records: VecDeque<Arc<LogRecord>>,
    next_seq: u64,
    next_op: u64,
    op: u64,
    device: Option<String>,
    sanitizer: Sanitizer,
    session: Option<Session>,
    /// Trace records are numerous and dropped unless someone wants them.
    trace: bool,
}

#[derive(Debug)]
struct Session {
    path: PathBuf,
    writer: BufWriter<File>,
}

/// A consistent copy of the log at one moment.
#[derive(Debug, Clone, Default)]
pub struct LogView {
    pub records: Vec<Arc<LogRecord>>,
}

impl Default for LogHub {
    fn default() -> Self {
        Self::new(Sanitizer::new())
    }
}

impl LogHub {
    #[must_use]
    pub fn new(sanitizer: Sanitizer) -> Self {
        let inner = Inner {
            records: VecDeque::new(),
            next_seq: 1,
            next_op: 1,
            op: 0,
            device: None,
            sanitizer,
            session: None,
            trace: false,
        };
        Self {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    /// A panic elsewhere must not take the log down with it.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Also writes every record to a new file in `folder`, one JSON per line.
    pub fn open_session(&self, folder: &Path) -> io::Result<PathBuf> {
        std::fs::create_dir_all(folder)?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mut path = folder.join(format!("{stamp}.jsonl"));
        let mut attempt = 1;
        let file = loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => break file,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 100 => {
                    attempt += 1;
                    path = folder.join(format!("{stamp}_{attempt}.jsonl"));
                }
                Err(e) => return Err(e),
            }
        };
        let mut inner = self.lock();
        let mut writer = BufWriter::new(file);
        for record in &inner.records {
            write_json(&mut writer, record)?;
        }
        writer.flush()?;
        inner.session = Some(Session {
            path: path.clone(),
            writer,
        });
        Ok(path)
    }

    #[must_use]
    pub fn session_path(&self) -> Option<PathBuf> {
        self.lock().session.as_ref().map(|s| s.path.clone())
    }

    pub fn set_trace(&self, enabled: bool) {
        self.lock().trace = enabled;
    }

    /// Registers a value that must never appear, such as a serial number.
    pub fn hide(&self, secret: &str) {
        self.lock().sanitizer.add_secret(secret);
    }

    #[must_use]
    pub fn sanitizer(&self) -> Sanitizer {
        self.lock().sanitizer.clone()
    }

    pub fn set_device(&self, model: Option<String>) {
        self.lock().device = model;
    }

    /// Starts a new operation. Records written from now on carry its number.
    pub fn begin_operation(&self) -> u64 {
        let mut inner = self.lock();
        inner.op = inner.next_op;
        inner.next_op += 1;
        inner.op
    }

    pub fn end_operation(&self) {
        self.lock().op = 0;
    }

    pub fn write(&self, entry: RecordBuilder) {
        let mut inner = self.lock();
        if entry.level == Level::Trace && !inner.trace {
            return;
        }
        let clean = |text: &str| inner.sanitizer.clean(text);
        let record = Arc::new(LogRecord {
            seq: inner.next_seq,
            at: Local::now(),
            level: entry.level,
            op: inner.op,
            module: entry.module,
            stage: entry.stage,
            args: entry
                .args
                .iter()
                .map(|(k, v)| (k.clone(), clean(v)))
                .collect(),
            details: entry.details.as_deref().map(clean),
            key: entry.key,
            code: entry.code,
            device: inner.device.clone(),
        });
        inner.next_seq += 1;
        if let Some(session) = &mut inner.session {
            // A full disk must not stop a flash. The records stay in memory.
            let _ = write_json(&mut session.writer, &record);
            if record.level > Level::Debug {
                let _ = session.writer.flush();
            }
        }
        if inner.records.len() == CAPACITY {
            inner.records.pop_front();
        }
        inner.records.push_back(record);
    }

    /// Empties the view. The session file keeps everything.
    pub fn clear(&self) {
        self.lock().records.clear();
    }

    /// Changes whenever a record is added or the log is cleared.
    #[must_use]
    pub fn version(&self) -> (u64, usize) {
        let inner = self.lock();
        (inner.next_seq, inner.records.len())
    }

    #[must_use]
    pub fn view(&self) -> LogView {
        LogView {
            records: self.lock().records.iter().cloned().collect(),
        }
    }
}

fn write_json(writer: &mut impl Write, record: &LogRecord) -> io::Result<()> {
    serde_json::to_writer(&mut *writer, record)?;
    writer.write_all(b"\n")
}
