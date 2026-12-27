//! Samsung model numbers.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A model number in its canonical `SM-S918B` form.
///
/// Comparison is exact. `SM-S918B` and `SM-S918U` share a commercial name and
/// are *not* interchangeable, so no helper here treats them as such.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModelNumber(String);

impl ModelNumber {
    /// Accepts `SM-S918B`, `sm-s918b/DS` and the bare `S918B` used in version strings.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let upper = text.trim().to_ascii_uppercase();
        // "/DS" marks a dual-SIM retail unit and is not part of the model.
        let base = upper.split(['/', ' ', '_']).next().unwrap_or_default();
        let bare = base.strip_prefix("SM-").unwrap_or(base);
        let letters = bare.chars().take_while(char::is_ascii_alphabetic).count();
        let digits = bare
            .chars()
            .skip(letters)
            .take_while(char::is_ascii_digit)
            .count();
        let plausible = (4..=9).contains(&bare.len())
            && bare.chars().all(|c| c.is_ascii_alphanumeric())
            && (1..=2).contains(&letters)
            && (3..=4).contains(&digits);
        plausible.then(|| Self(format!("SM-{bare}")))
    }

    /// `SM-S918B`
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `S918B`, the form embedded in firmware version strings.
    #[must_use]
    pub fn bare(&self) -> &str {
        self.0.strip_prefix("SM-").unwrap_or(&self.0)
    }

    /// True when both models are regional variants of one design, such as
    /// `SM-S918B` and `SM-S918U`. Used only to word an explanation.
    #[must_use]
    pub fn same_family(&self, other: &Self) -> bool {
        self != other && self.family() == other.family()
    }

    fn family(&self) -> &str {
        let bare = self.bare();
        let end = bare
            .rfind(|c: char| c.is_ascii_digit())
            .map_or(bare.len(), |i| i + 1);
        &bare[..end]
    }
}

impl fmt::Display for ModelNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_the_usual_spellings() {
        for text in [
            "SM-S918B",
            "sm-s918b",
            "S918B",
            " SM-S918B/DS ",
            "SM-S918B_DS",
        ] {
            assert_eq!(
                ModelNumber::parse(text).unwrap().as_str(),
                "SM-S918B",
                "{text}"
            );
        }
        assert_eq!(ModelNumber::parse("SM-G991U1").unwrap().bare(), "G991U1");
        assert_eq!(ModelNumber::parse("SM-A0466").unwrap().as_str(), "SM-A0466");
    }

    #[test]
    fn rejects_names_that_are_not_models() {
        for text in [
            "",
            "Galaxy S23 Ultra",
            "SM-",
            "S9",
            "12345",
            "ABCDEFGHIJKL",
            "SM-S918B\u{e9}",
        ] {
            assert!(ModelNumber::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn variants_of_one_family_are_still_different_models() {
        let global = ModelNumber::parse("SM-S918B").unwrap();
        let american = ModelNumber::parse("SM-S918U").unwrap();
        assert_ne!(global, american);
        assert!(global.same_family(&american));
        assert!(!global.same_family(&global));
        assert!(!global.same_family(&ModelNumber::parse("SM-S911B").unwrap()));
    }
}
