use chrono::{DateTime, Local};
use rustodin_core::{Lang, i18n};
use rustodin_diagnostics::{ErrorCode, Stage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Level {
    Trace,
    Debug,
    Info,
    Success,
    Warning,
    Error,
    Critical,
}

impl Level {
    pub const ALL: [Self; 7] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Success,
        Self::Warning,
        Self::Error,
        Self::Critical,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Success => "SUCCESS",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Critical => "CRITICAL",
        }
    }

    /// Shown only in technical mode.
    #[must_use]
    pub const fn is_technical(self) -> bool {
        matches!(self, Self::Trace | Self::Debug)
    }
}

/// The part of the program that wrote the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Module {
    App,
    Usb,
    Adb,
    Protocol,
    Firmware,
    Validator,
    Flash,
    Storage,
}

impl Module {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::App => "APP",
            Self::Usb => "USB",
            Self::Adb => "ADB",
            Self::Protocol => "PROTOCOL",
            Self::Firmware => "FIRMWARE",
            Self::Validator => "VALIDATOR",
            Self::Flash => "FLASH",
            Self::Storage => "STORAGE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogRecord {
    pub seq: u64,
    pub at: DateTime<Local>,
    pub level: Level,
    /// Groups the records of one operation. Zero is "no operation".
    pub op: u64,
    pub module: Module,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub stage: Option<Stage>,
    /// Translation key, or literal text when no translation exists.
    pub key: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub args: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub code: Option<ErrorCode>,
    /// Model of the device involved, never its serial number.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub device: Option<String>,
}

impl LogRecord {
    #[must_use]
    pub fn message(&self, lang: Lang) -> String {
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        i18n::fill(lang.t(&self.key), &args)
    }

    /// One line. The technical form adds the operation, module, stage and code.
    #[must_use]
    pub fn line(&self, lang: Lang, technical: bool) -> String {
        let time = self.at.format("%H:%M:%S");
        let message = self.message(lang);
        let code = self.code.map(|c| format!(" [{c}]")).unwrap_or_default();
        if !technical {
            return format!("[{time}] [{}] {message}{code}", self.level.label());
        }
        let time = self.at.format("%H:%M:%S%.3f");
        let stage = self
            .stage
            .map(|s| format!(" ({})", lang.t(s.key())))
            .unwrap_or_default();
        let details = self
            .details
            .as_ref()
            .map(|d| format!(" | {d}"))
            .unwrap_or_default();
        format!(
            "[{time}] [{}] #{} {}{stage}: {message}{code}{details}",
            self.level.label(),
            self.op,
            self.module.label(),
        )
    }
}

/// Fields of a record that is about to be written.
#[derive(Debug, Clone)]
pub struct RecordBuilder {
    pub(crate) level: Level,
    pub(crate) module: Module,
    pub(crate) key: String,
    pub(crate) args: Vec<(String, String)>,
    pub(crate) stage: Option<Stage>,
    pub(crate) details: Option<String>,
    pub(crate) code: Option<ErrorCode>,
}

impl RecordBuilder {
    #[must_use]
    pub fn new(level: Level, module: Module, key: impl Into<String>) -> Self {
        Self {
            level,
            module,
            key: key.into(),
            args: Vec::new(),
            stage: None,
            details: None,
            code: None,
        }
    }

    #[must_use]
    pub fn arg(mut self, name: &str, value: impl ToString) -> Self {
        self.args.push((name.to_owned(), value.to_string()));
        self
    }

    #[must_use]
    pub const fn stage(mut self, stage: Stage) -> Self {
        self.stage = Some(stage);
        self
    }

    #[must_use]
    pub fn details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    #[must_use]
    pub const fn code(mut self, code: ErrorCode) -> Self {
        self.code = Some(code);
        self
    }
}

/// What the log view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub levels: Vec<Level>,
    pub device: Option<String>,
    pub search: String,
    pub technical: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            levels: Level::ALL.to_vec(),
            device: None,
            search: String::new(),
            technical: false,
        }
    }
}

impl Filter {
    #[must_use]
    pub fn accepts(&self, record: &LogRecord, lang: Lang) -> bool {
        if !self.technical && record.level.is_technical() {
            return false;
        }
        if !self.levels.contains(&record.level) {
            return false;
        }
        if self.device.is_some() && self.device != record.device {
            return false;
        }
        let needle = self.search.trim().to_lowercase();
        needle.is_empty() || record.line(lang, true).to_lowercase().contains(&needle)
    }
}
