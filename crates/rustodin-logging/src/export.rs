use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::Arc;

use rustodin_core::Lang;

use crate::{LogRecord, LogView};

/// Writes a readable log. The caller chooses the file; an existing one is
/// replaced, because the save dialog already asked about it.
pub fn export_text(
    records: &[Arc<LogRecord>],
    lang: Lang,
    technical: bool,
    path: &Path,
) -> io::Result<()> {
    let mut out = io::BufWriter::new(std::fs::File::create(path)?);
    for record in records {
        writeln!(out, "{}", record.line(lang, technical))?;
    }
    out.flush()
}

/// Writes a JSON array with every field, plus the message in `lang`.
pub fn export_json(records: &[Arc<LogRecord>], lang: Lang, path: &Path) -> io::Result<()> {
    let values: Vec<serde_json::Value> = records
        .iter()
        .map(|record| {
            let mut value = serde_json::to_value(record.as_ref())?;
            if let Some(object) = value.as_object_mut() {
                object.insert("message".into(), record.message(lang).into());
            }
            Ok(value)
        })
        .collect::<serde_json::Result<_>>()?;
    let mut out = io::BufWriter::new(std::fs::File::create(path)?);
    serde_json::to_writer_pretty(&mut out, &values)?;
    out.write_all(b"\n")?;
    out.flush()
}

impl LogView {
    /// Reads a session file. Damaged lines are skipped, since a crash may have
    /// cut the last one.
    pub fn load(path: &Path) -> io::Result<Self> {
        let reader = io::BufReader::new(std::fs::File::open(path)?);
        let mut records = Vec::new();
        for line in reader.lines() {
            if let Ok(record) = serde_json::from_str::<LogRecord>(&line?) {
                records.push(Arc::new(record));
            }
        }
        Ok(Self { records })
    }
}
