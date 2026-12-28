//! The device and the firmware side by side, and the two reports that can be
//! saved on their own.

use std::cmp::Ordering;
use std::fmt::{Display, Write as _};
use std::path::Path;

use chrono::Local;
use rustodin_core::{DeviceFact, FirmwareFact, Lang, Sourced};
use rustodin_validator::{Check, Outcome};

use crate::{App, Snapshot, VERSION};

/// How the firmware compares with the device in one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Same,
    Newer,
    Older,
    Different,
    Unknown,
}

impl Relation {
    /// Translation key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Same => "gui.compare.same",
            Self::Newer => "gui.compare.newer",
            Self::Older => "gui.compare.older",
            Self::Different => "gui.compare.different",
            Self::Unknown => "gui.compare.unknown",
        }
    }

    /// `ordered` says whether a larger value is newer.
    fn between(device: Option<&str>, firmware: Option<&str>, ordered: bool) -> Self {
        let (Some(device), Some(firmware)) = (device, firmware) else {
            return Self::Unknown;
        };
        if device == firmware {
            return Self::Same;
        }
        if !ordered {
            return Self::Different;
        }
        let key = |text: &str| -> Vec<u32> {
            // "14", "6.1" and "2025-06-01" compare by their numbers. The
            // bootloader revision continues with letters after 9.
            text.split(['.', '-'])
                .map(|part| {
                    part.parse()
                        .ok()
                        .or_else(|| u32::from_str_radix(part, 36).ok())
                        .unwrap_or(0)
                })
                .collect()
        };
        match key(firmware).cmp(&key(device)) {
            Ordering::Greater => Self::Newer,
            Ordering::Less => Self::Older,
            Ordering::Equal => Self::Same,
        }
    }
}

/// One thing that is known about the device, the firmware or both.
#[derive(Debug, Clone, Copy)]
pub struct ComparisonRow<'a> {
    pub fact: DeviceFact,
    pub device: Option<&'a Sourced<String>>,
    pub firmware: Option<&'a Sourced<String>>,
    pub relation: Relation,
}

/// Facts that exist on both sides. The flag says whether a larger value is
/// newer. None of them identifies a person or a unit.
const PAIRS: [(DeviceFact, FirmwareFact, bool); 8] = [
    (DeviceFact::Model, FirmwareFact::Model, false),
    (
        DeviceFact::AndroidVersion,
        FirmwareFact::AndroidVersion,
        true,
    ),
    (DeviceFact::OneUi, FirmwareFact::OneUi, true),
    (
        DeviceFact::BootloaderRevision,
        FirmwareFact::BootloaderRevision,
        true,
    ),
    (DeviceFact::SecurityPatch, FirmwareFact::SecurityPatch, true),
    (DeviceFact::Csc, FirmwareFact::Csc, false),
    (DeviceFact::BuildNumber, FirmwareFact::BuildNumber, false),
    (DeviceFact::Codename, FirmwareFact::Codename, false),
];

impl Snapshot {
    /// The device and the selected firmware, fact by fact.
    #[must_use]
    pub fn comparison(&self) -> Vec<ComparisonRow<'_>> {
        PAIRS
            .iter()
            .map(|(on_device, in_firmware, ordered)| {
                let device = self.device.as_ref().and_then(|d| d.facts.get(on_device));
                let firmware = self.firmware_fact(*in_firmware);
                ComparisonRow {
                    fact: *on_device,
                    device,
                    firmware,
                    relation: Relation::between(
                        device.map(|v| v.value.as_str()),
                        firmware.map(|v| v.value.as_str()),
                        *ordered,
                    ),
                }
            })
            .collect()
    }

    /// Whether there is anything to compare.
    #[must_use]
    pub fn can_compare(&self) -> bool {
        self.device.is_some() || !self.firmware.is_empty()
    }

    fn comparison_text(&self, lang: Lang) -> String {
        let mut out = Text::new(lang.t("gui.compare.title"));
        self.subject(&mut out, lang);
        for row in self.comparison() {
            out.line("");
            out.line(format!(
                "{}: {}",
                lang.t(row.fact.key()),
                lang.t(row.relation.key())
            ));
            for (side, value) in [
                ("gui.compare.device", row.device),
                ("gui.compare.firmware", row.firmware),
            ] {
                // Where a value came from says how far it can be trusted.
                let value = value.map_or_else(
                    || lang.t("gui.unavailable").to_owned(),
                    |v| {
                        format!(
                            "{} ({}, {})",
                            v.value,
                            lang.t(v.source.key()),
                            lang.t(v.confidence.key())
                        )
                    },
                );
                out.line(format!("  {}: {value}", lang.t(side)));
            }
        }
        out.0
    }

    fn compatibility_text(&self, lang: Lang) -> Option<String> {
        let report = self.report.as_ref()?;
        let mut out = Text::new(lang.t("gui.compatibility.title"));
        self.subject(&mut out, lang);
        out.line("");
        out.line(lang.t(report.verdict.key()));
        out.line(lang.t(report.verdict.meaning_key()));
        let passed = report.checks.iter().filter(|c| c.outcome == Outcome::Pass);
        for check in report.reasons().into_iter().chain(passed) {
            out.line("");
            out.check(check, lang);
        }
        Some(out.0)
    }

    /// What the report is about: the program, the device and the files.
    fn subject(&self, out: &mut Text, lang: Lang) {
        out.line(format!(
            "Rustodin {VERSION}, {}",
            Local::now().format("%Y-%m-%d %H:%M")
        ));
        out.line("");
        let device = self.device.as_ref().map(|device| {
            let known = [DeviceFact::MarketingName, DeviceFact::Model]
                .into_iter()
                .filter_map(|fact| device.text(fact))
                .collect::<Vec<_>>()
                .join(", ");
            if known.is_empty() {
                lang.t(device.mode.key()).to_owned()
            } else {
                known
            }
        });
        out.line(format!(
            "{}: {}",
            lang.t("report.device"),
            device.as_deref().unwrap_or(lang.t("gui.unavailable"))
        ));
        if self.simulator.is_some() {
            out.line(lang.t("report.simulated"));
        }
        for (slot, package) in self.firmware.packages() {
            out.line(format!("{slot}: {}", package.file_name()));
        }
    }
}

/// A report being written, line by line.
struct Text(String);

impl Text {
    fn new(title: &str) -> Self {
        let mut text = Self(String::new());
        text.line(title);
        text.line("=".repeat(title.chars().count()));
        text
    }

    fn line(&mut self, line: impl Display) {
        // Writing to a string cannot fail.
        let _ = writeln!(self.0, "{line}");
    }

    fn check(&mut self, check: &Check, lang: Lang) {
        let mark = match check.outcome {
            Outcome::Pass => "OK",
            Outcome::Attention => "!",
            Outcome::Fail => "X",
            Outcome::Unknown => "?",
        };
        let code = check.code.map(|c| format!(" ({c})")).unwrap_or_default();
        self.line(format!("[{mark}] {}{code}", check.title(lang)));
        self.line(format!("  {}", check.explanation(lang)));
    }
}

impl App {
    /// Saves the comparison between the device and the firmware as text. It
    /// returns whether the file was written.
    pub fn save_comparison(&mut self, path: &Path) -> bool {
        let text = self.snapshot().comparison_text(self.settings.lang());
        let text = self.log.sanitizer().clean(&text);
        self.save_text(path, &text)
    }

    /// Saves the compatibility report as text. There is none before the first
    /// analysis.
    pub fn save_compatibility(&mut self, path: &Path) -> bool {
        let text = self.snapshot().compatibility_text(self.settings.lang());
        let Some(text) = text else { return false };
        let text = self.log.sanitizer().clean(&text);
        self.save_text(path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        let compare = |d, f| Relation::between(Some(d), Some(f), true);
        assert_eq!(compare("9", "14"), Relation::Newer);
        assert_eq!(compare("9", "A"), Relation::Newer);
        assert_eq!(compare("A", "9"), Relation::Older);
        assert_eq!(compare("6.1", "6.1.1"), Relation::Newer);
        assert_eq!(compare("2025-06-01", "2025-01-01"), Relation::Older);
        assert_eq!(
            Relation::between(Some("ZTO"), Some("OXM"), false),
            Relation::Different
        );
        assert_eq!(Relation::between(None, Some("14"), true), Relation::Unknown);
    }
}
