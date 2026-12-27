//! Samsung model numbers.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::catalog::{self, PREFIXES};

/// A model number in its canonical `SM-S918B` form.
///
/// Comparison is exact. `SM-S918B` and `SM-S918U` share a commercial name and
/// are *not* interchangeable, so no helper here treats them as such.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModelNumber(String);

impl ModelNumber {
    /// Accepts `SM-S918B`, `sm-s918b/DS`, the bare `S918B` used in version
    /// strings, and every number of the built-in list, such as `GT-I9300`.
    ///
    /// A number outside the list is accepted when it is written like one of
    /// Samsung's, because new devices appear all the time.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let upper = text.trim().to_ascii_uppercase();
        if let Some(known) = catalog::find(&upper) {
            return Some(Self(known.number.to_owned()));
        }
        // AT&T units report "SAMSUNG-SM-G900A". "/DS" marks a dual-SIM retail
        // unit and is not part of the model.
        let upper = upper.strip_prefix("SAMSUNG-").unwrap_or(&upper);
        let base = upper.split(['/', ' ', '_']).next().unwrap_or_default();
        if let Some(known) = catalog::find(base) {
            return Some(Self(known.number.to_owned()));
        }
        if let Some(japanese) = japanese(base) {
            return Some(Self(japanese));
        }
        match base.split_once('-') {
            Some((prefix, rest)) => {
                (PREFIXES.contains(&prefix) && plausible(rest)).then(|| Self(base.to_owned()))
            }
            // Only the current family is still getting new numbers.
            None => plausible(base).then(|| Self(format!("SM-{base}"))),
        }
    }

    /// `SM-S918B`
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `Galaxy S23 Ultra`, when the built-in list has it.
    #[must_use]
    pub fn name(&self) -> Option<&'static str> {
        catalog::find(&self.0)
            .map(|known| known.name)
            .filter(|name| !name.is_empty())
    }

    /// True when both models are regional variants of one design, such as
    /// `SM-S918B` and `SM-S918U`. Used only to word an explanation.
    #[must_use]
    pub fn same_family(&self, other: &Self) -> bool {
        // Japanese numbers count the devices of a season, not the designs.
        self != other && !self.0.starts_with("SC") && self.family() == other.family()
    }

    fn family(&self) -> &str {
        let end = self
            .0
            .rfind(|c: char| c.is_ascii_digit())
            .map_or(self.0.len(), |i| i + 1);
        &self.0[..end]
    }
}

/// `S918B`, `G991U1` or `A0466`.
fn plausible(bare: &str) -> bool {
    let letters = bare.chars().take_while(char::is_ascii_alphabetic).count();
    let digits = bare
        .chars()
        .skip(letters)
        .take_while(char::is_ascii_digit)
        .count();
    (4..=9).contains(&bare.len())
        && bare.chars().all(|c| c.is_ascii_alphanumeric())
        && (1..=2).contains(&letters)
        && (3..=4).contains(&digits)
}

/// Docomo writes `SC-51A`, and `SC51A` in versions. KDDI writes `SCG33`.
fn japanese(text: &str) -> Option<String> {
    let rest = text.strip_prefix("SC")?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    match rest.as_bytes() {
        [a, b, c] if a.is_ascii_digit() && b.is_ascii_digit() && c.is_ascii_uppercase() => {
            Some(format!("SC-{rest}"))
        }
        [b'G' | b'V' | b'L' | b'T', a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
            Some(format!("SC{rest}"))
        }
        _ => None,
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
        for (text, number) in [
            ("G991U1", "SM-G991U1"),
            ("SM-A0466", "SM-A0466"),
            ("SAMSUNG-SM-G900A", "SM-G900A"),
            ("SAMSUNG-SGH-I337", "SGH-I337"),
            ("I9300", "GT-I9300"),
            ("gt-i9300", "GT-I9300"),
            ("SC01K", "SC-01K"),
            ("SCG33", "SCG33"),
            ("Galaxy Nexus", "Galaxy Nexus"),
        ] {
            assert_eq!(ModelNumber::parse(text).unwrap().as_str(), number, "{text}");
        }
    }

    #[test]
    fn numbers_that_are_not_in_the_list_are_accepted() {
        for (text, number) in [
            ("SM-S999Z", "SM-S999Z"),
            ("S999Z", "SM-S999Z"),
            ("GT-Z9999", "GT-Z9999"),
            ("SC99Z", "SC-99Z"),
            ("SCG99", "SCG99"),
        ] {
            assert!(catalog::find(text).is_none(), "{text} is known by now");
            let model = ModelNumber::parse(text).unwrap();
            assert_eq!((model.as_str(), model.name()), (number, None), "{text}");
        }
    }

    #[test]
    fn known_models_have_a_name() {
        let model = ModelNumber::parse("S918B").unwrap();
        assert_eq!(model.name(), Some("Galaxy S23 Ultra"));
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
            // Other brands.
            "GT-7550",
            "Pixel 9 Pro",
            "2201116SG",
            "XT2201-1",
            "CPH2451",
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
        let (note8, note9) = (ModelNumber::parse("SC-01K"), ModelNumber::parse("SC-01L"));
        assert!(!note8.unwrap().same_family(&note9.unwrap()));
    }
}
