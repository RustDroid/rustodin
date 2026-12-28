use rustodin_core::Lang;
use rustodin_diagnostics::ErrorCode;
use serde::Serialize;

use crate::CheckId;

/// Answer of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    /// Allowed, but the user should know something first.
    Attention,
    /// A known incompatibility. Blocks the flash.
    Fail,
    /// The information needed is not available.
    Unknown,
}

/// The four answers the program gives about a device and a firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Compatible,
    Attention,
    Incompatible,
    /// Something essential could not be checked. This is not a "probably yes".
    NotVerified,
}

impl Verdict {
    pub const ALL: [Self; 4] = [
        Self::Compatible,
        Self::Attention,
        Self::Incompatible,
        Self::NotVerified,
    ];

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Compatible => "verdict.compatible",
            Self::Attention => "verdict.attention",
            Self::Incompatible => "verdict.incompatible",
            Self::NotVerified => "verdict.not_verified",
        }
    }

    /// One sentence saying what the verdict means and does not mean.
    #[must_use]
    pub const fn meaning_key(self) -> &'static str {
        match self {
            Self::Compatible => "verdict.compatible_meaning",
            Self::Attention => "verdict.attention_meaning",
            Self::Incompatible => "verdict.incompatible_meaning",
            Self::NotVerified => "verdict.not_verified_meaning",
        }
    }

    /// Whether the engine lets a flash proceed to the user's confirmation.
    #[must_use]
    pub const fn allows_flash(self) -> bool {
        matches!(self, Self::Compatible | Self::Attention)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub id: CheckId,
    pub outcome: Outcome,
    /// Without an answer to a critical check there is no positive verdict.
    pub critical: bool,
    /// Translation key of the explanation, under `check.<id>`.
    pub key: String,
    pub args: Vec<(String, String)>,
    pub code: Option<ErrorCode>,
}

impl Check {
    #[must_use]
    pub fn title(&self, lang: Lang) -> &'static str {
        lang.t(self.id.title_key())
    }

    #[must_use]
    pub fn explanation(&self, lang: Lang) -> String {
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        lang.tf(&self.key, &args)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub verdict: Verdict,
    pub checks: Vec<Check>,
    /// The flash is refused only because this official firmware could not be
    /// matched to the device. The user may take the responsibility for that,
    /// and for nothing else.
    pub unrecognized: bool,
}

impl Report {
    #[must_use]
    pub fn new(checks: Vec<Check>) -> Self {
        let any = |test: &dyn Fn(&Check) -> bool| checks.iter().any(test);
        let verdict = if any(&|c| c.outcome == Outcome::Fail) {
            Verdict::Incompatible
        } else if checks.is_empty() || any(&|c| c.outcome == Outcome::Unknown && c.critical) {
            Verdict::NotVerified
        } else if any(&|c| matches!(c.outcome, Outcome::Attention | Outcome::Unknown)) {
            Verdict::Attention
        } else {
            Verdict::Compatible
        };
        Self {
            verdict,
            checks,
            unrecognized: false,
        }
    }

    /// `official` tells whether the firmware looks like a Samsung release.
    #[must_use]
    pub(crate) fn with_origin(mut self, official: bool) -> Self {
        let blocks =
            |c: &Check| c.outcome == Outcome::Fail || (c.outcome == Outcome::Unknown && c.critical);
        // A damaged file, an older bootloader, an image without a partition or
        // a firmware that names another device is never a matter of opinion.
        let forgivable = |c: &Check| {
            (c.id == CheckId::Model && c.code != Some(ErrorCode::FwOtherDevice))
                || (c.id == CheckId::Bootloader && c.outcome == Outcome::Unknown)
        };
        self.unrecognized = official
            && !self.checks.is_empty()
            && !self.verdict.allows_flash()
            && self.checks.iter().filter(|c| blocks(c)).all(forgivable);
        self
    }

    /// The checks behind the verdict, most serious first.
    #[must_use]
    pub fn reasons(&self) -> Vec<&Check> {
        let rank = |c: &Check| match (c.outcome, c.critical) {
            (Outcome::Fail, _) => 0,
            (Outcome::Unknown, true) => 1,
            (Outcome::Attention, _) => 2,
            (Outcome::Unknown, false) => 3,
            (Outcome::Pass, _) => 4,
        };
        let mut reasons: Vec<&Check> = self
            .checks
            .iter()
            .filter(|c| c.outcome != Outcome::Pass)
            .collect();
        reasons.sort_by_key(|c| rank(c));
        reasons
    }

    #[must_use]
    pub fn get(&self, id: CheckId) -> Option<&Check> {
        self.checks.iter().find(|c| c.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(outcome: Outcome, critical: bool) -> Check {
        Check {
            id: CheckId::Model,
            outcome,
            critical,
            key: String::new(),
            args: vec![],
            code: None,
        }
    }

    #[test]
    fn the_worst_answer_wins() {
        use Outcome::{Attention, Fail, Pass, Unknown};
        let cases: [(&[(Outcome, bool)], Verdict); 7] = [
            (&[(Pass, true), (Pass, false)], Verdict::Compatible),
            (&[(Pass, true), (Attention, false)], Verdict::Attention),
            (&[(Pass, true), (Unknown, false)], Verdict::Attention),
            (&[(Pass, true), (Unknown, true)], Verdict::NotVerified),
            (&[(Attention, true), (Unknown, true)], Verdict::NotVerified),
            (&[(Unknown, true), (Fail, false)], Verdict::Incompatible),
            (&[], Verdict::NotVerified),
        ];
        for (checks, expected) in cases {
            let report = Report::new(checks.iter().map(|(o, c)| check(*o, *c)).collect());
            assert_eq!(report.verdict, expected, "{checks:?}");
        }
    }

    #[test]
    fn only_positive_verdicts_allow_a_flash() {
        assert!(Verdict::Compatible.allows_flash() && Verdict::Attention.allows_flash());
        assert!(!Verdict::Incompatible.allows_flash() && !Verdict::NotVerified.allows_flash());
    }
}
