//! The support report: everything useful for asking for help and nothing that
//! identifies the user or the unit.

use std::fmt::Write as _;

use chrono::{DateTime, Local};
use rustodin_core::{DeviceFact, DeviceProfile, Lang, Sanitizer};

use crate::Diagnosis;

#[derive(Debug, Default)]
pub struct SupportReport<'a> {
    pub version: &'a str,
    pub device: Option<&'a DeviceProfile>,
    /// Slot label and file name.
    pub firmware: Vec<(String, String)>,
    pub verdict: Option<String>,
    pub diagnosis: Option<&'a Diagnosis>,
    /// The last operation, even if it was in another session.
    pub operation: Option<String>,
    /// When the log begins. Its lines only have the time.
    pub since: Option<DateTime<Local>>,
    pub log: Vec<String>,
}

impl SupportReport<'_> {
    #[must_use]
    pub fn render(&self, lang: Lang, sanitizer: &Sanitizer) -> String {
        let mut out = String::new();
        let mut line = |s: String| {
            let _ = writeln!(out, "{s}");
        };
        line(format!("Rustodin {}", self.version));
        line(format!(
            "{} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        if let Some(device) = self.device {
            line(String::new());
            line(format!("## {}", lang.t("report.device")));
            if device.simulated {
                line(lang.t("report.simulated").to_owned());
            }
            line(format!(
                "{}: {}",
                lang.t("report.mode"),
                lang.t(device.mode.key())
            ));
            for (fact, value) in &device.facts {
                // Masking is not enough here: the report is meant to be public.
                if !fact.is_personal() {
                    line(format!(
                        "{}: {}",
                        lang.t(DeviceFact::key(*fact)),
                        value.value
                    ));
                }
            }
        }
        if !self.firmware.is_empty() {
            line(String::new());
            line(format!("## {}", lang.t("report.firmware")));
            for (slot, name) in &self.firmware {
                line(format!("{slot}: {name}"));
            }
        }
        if let Some(verdict) = &self.verdict {
            line(format!("{}: {verdict}", lang.t("report.verdict")));
        }
        if let Some(diagnosis) = self.diagnosis {
            line(String::new());
            line(format!("## {}", lang.t("report.problem")));
            line(diagnosis.render(lang, sanitizer));
        }
        if let Some(operation) = &self.operation {
            line(String::new());
            line(format!("## {}", lang.t("report.operation")));
            line(operation.clone());
        }
        if !self.log.is_empty() {
            line(String::new());
            let since = self.since.map(|at| at.format(", %Y-%m-%d").to_string());
            let since = since.unwrap_or_default();
            line(format!("## {}{since}", lang.t("report.log")));
            for entry in &self.log {
                line(entry.clone());
            }
        }
        sanitizer.clean(&out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustodin_core::{Confidence, ConnectionMode, Source};

    #[test]
    fn personal_data_never_reaches_the_report() {
        let mut device = DeviceProfile::new(ConnectionMode::AndroidAdb);
        device.set(
            DeviceFact::Model,
            "SM-S918B",
            Source::AdbProperty,
            Confidence::High,
        );
        device.set(
            DeviceFact::Serial,
            "ce0718271a2b",
            Source::AdbProperty,
            Confidence::High,
        );
        let report = SupportReport {
            version: "0.0.0",
            device: Some(&device),
            log: vec!["opened /home/someone/fw.tar for user@example.com".into()],
            ..SupportReport::default()
        };
        let text = report.render(Lang::EnUs, &Sanitizer::new().with_home("/home/someone"));
        assert!(text.contains("SM-S918B"));
        for secret in ["ce07", "2b\n", "someone", "user@example.com"] {
            assert!(!text.contains(secret), "{secret} leaked:\n{text}");
        }
    }
}
