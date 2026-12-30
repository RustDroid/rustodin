use std::fmt::Write as _;

use chrono::{DateTime, Local};
use rustodin_core::{Lang, Sanitizer};
use serde::{Deserialize, Serialize};

use crate::{Coded, ErrorCode};

/// What the program was doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Startup,
    Detection,
    Identification,
    Loading,
    Integrity,
    Compatibility,
    Connection,
    PitRead,
    DryRun,
    Preparation,
    Transfer,
    Finish,
    Tools,
    Settings,
}

impl Stage {
    pub const ALL: [Self; 14] = [
        Self::Startup,
        Self::Detection,
        Self::Identification,
        Self::Loading,
        Self::Integrity,
        Self::Compatibility,
        Self::Connection,
        Self::PitRead,
        Self::DryRun,
        Self::Preparation,
        Self::Transfer,
        Self::Finish,
        Self::Tools,
        Self::Settings,
    ];

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Startup => "stage.startup",
            Self::Detection => "stage.detection",
            Self::Identification => "stage.identification",
            Self::Loading => "stage.loading",
            Self::Integrity => "stage.integrity",
            Self::Compatibility => "stage.compatibility",
            Self::Connection => "stage.connection",
            Self::PitRead => "stage.pit_read",
            Self::DryRun => "stage.dry_run",
            Self::Preparation => "stage.preparation",
            Self::Transfer => "stage.transfer",
            Self::Finish => "stage.finish",
            Self::Tools => "stage.tools",
            Self::Settings => "stage.settings",
        }
    }
}

/// What is known about the device when something fails. There is deliberately no
/// variant for "the device is fine": the program cannot know that.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceCondition {
    /// No command reached the device in this operation.
    NotContacted,
    /// Only commands that read were sent.
    OnlyRead,
    /// It was asked to restart or to open the sideload, and nothing else.
    OnlyRestarted,
    /// Writing started. `completed` lists partitions the device confirmed and
    /// `current` the one that was being written.
    WriteStarted {
        completed: Vec<String>,
        current: Option<String>,
    },
    #[default]
    Unknown,
}

impl DeviceCondition {
    #[must_use]
    pub fn describe(&self, lang: Lang) -> String {
        match self {
            Self::NotContacted => lang.t("condition.not_contacted").to_owned(),
            Self::OnlyRead => lang.t("condition.only_read").to_owned(),
            Self::OnlyRestarted => lang.t("condition.only_restarted").to_owned(),
            Self::Unknown => lang.t("condition.unknown").to_owned(),
            Self::WriteStarted { completed, current } => {
                let none = lang.t("condition.none");
                let done = if completed.is_empty() {
                    none.to_owned()
                } else {
                    completed.join(", ")
                };
                lang.tf(
                    "condition.write_started",
                    &[
                        ("completed", &done),
                        ("current", current.as_deref().unwrap_or(none)),
                    ],
                )
            }
        }
    }
}

/// One failure, with everything needed to explain it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnosis {
    pub code: ErrorCode,
    pub stage: Stage,
    /// The message exactly as the lower layer produced it.
    pub original: String,
    /// Labelled values such as "Firmware: revision 3". Labels are translation keys.
    pub context: Vec<(String, String)>,
    pub condition: DeviceCondition,
    pub at: DateTime<Local>,
}

impl Diagnosis {
    #[must_use]
    pub fn new(code: ErrorCode, stage: Stage, original: impl Into<String>) -> Self {
        Self {
            code,
            stage,
            original: original.into(),
            context: Vec::new(),
            condition: DeviceCondition::NotContacted,
            at: Local::now(),
        }
    }

    #[must_use]
    pub fn of(error: &(impl Coded + std::error::Error), stage: Stage) -> Self {
        Self::new(error.code(), stage, error.to_string())
    }

    #[must_use]
    pub fn with(mut self, label_key: &str, value: impl Into<String>) -> Self {
        self.context.push((label_key.to_owned(), value.into()));
        self
    }

    #[must_use]
    pub fn on_device(mut self, condition: DeviceCondition) -> Self {
        self.condition = condition;
        self
    }

    /// Plain text for the clipboard and the terminal, already sanitized.
    #[must_use]
    pub fn render(&self, lang: Lang, sanitizer: &Sanitizer) -> String {
        let text = self.code.text(lang);
        let mut out = String::new();
        let mut line = |s: &str| {
            let _ = writeln!(out, "{s}");
        };
        line(&format!("{}: {}", lang.t("diagnosis.error"), self.code));
        line(&text.name);
        line("");
        line(&text.what);
        for (label, value) in &self.context {
            line(&format!("  {}: {value}", lang.t(label)));
        }
        for (title, items) in [
            ("diagnosis.causes", &text.causes),
            ("diagnosis.fixes", &text.fixes),
        ] {
            line("");
            line(&format!("{}:", lang.t(title)));
            for item in items {
                line(&format!("  - {item}"));
            }
        }
        line("");
        let facts = [
            (
                "diagnosis.severity",
                lang.t(self.code.severity().key()).to_owned(),
            ),
            ("diagnosis.stage", lang.t(self.stage.key()).to_owned()),
            (
                "diagnosis.retry",
                lang.t(self.code.retry().key()).to_owned(),
            ),
            ("diagnosis.condition", self.condition.describe(lang)),
            ("diagnosis.original", self.original.clone()),
            (
                "diagnosis.time",
                self.at.format("%Y-%m-%d %H:%M:%S").to_string(),
            ),
        ];
        for (label, value) in facts {
            line(&format!("{}: {value}", lang.t(label)));
        }
        sanitizer.clean(&out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_is_translated() {
        let keys = Stage::ALL.iter().map(|s| s.key()).chain([
            "condition.not_contacted",
            "condition.only_read",
            "condition.unknown",
            "condition.none",
            "condition.write_started",
            "diagnosis.error",
            "diagnosis.causes",
            "diagnosis.fixes",
            "diagnosis.severity",
            "diagnosis.stage",
            "diagnosis.retry",
            "diagnosis.condition",
            "diagnosis.original",
            "diagnosis.time",
        ]);
        let more = ErrorCode::ALL
            .iter()
            .flat_map(|c| [c.severity().key(), c.retry().key()]);
        for key in keys.chain(more) {
            assert!(Lang::EnUs.has(key), "{key}");
        }
    }

    #[test]
    fn the_copy_is_complete_and_sanitized() {
        let diagnosis = Diagnosis::new(
            ErrorCode::FwBootOlder,
            Stage::Compatibility,
            "serial R5CT1234XYZ",
        )
        .with("context.installed_revision", "5")
        .with("context.firmware_revision", "3");
        for lang in Lang::ALL {
            let text = diagnosis.render(lang, &Sanitizer::new());
            assert!(
                text.contains("FW-BOOT-002") && text.contains(": 5") && text.contains(": 3"),
                "{text}"
            );
            assert!(!text.contains("R5CT1234XYZ"), "{text}");
        }
    }

    #[test]
    fn an_interrupted_write_names_the_partitions() {
        let condition = DeviceCondition::WriteStarted {
            completed: vec!["BOOT".into(), "SUPER".into()],
            current: Some("VBMETA".into()),
        };
        let text = condition.describe(Lang::PtBr);
        assert!(
            text.contains("BOOT, SUPER") && text.contains("VBMETA"),
            "{text}"
        );
    }
}
