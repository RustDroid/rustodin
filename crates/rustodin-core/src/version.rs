//! Samsung firmware version strings.
//!
//! The layout is a community convention, not a published specification:
//!
//! ```text
//! S918B XXU 3 B W K 5
//! |     |   | | | | `- build of that month
//! |     |   | | | `--- month, A = January
//! |     |   | | `----- year, A = 2001
//! |     |   | `------- major update letter
//! |     |   `--------- bootloader ("binary") revision
//! |     `------------- region and kind, or the CSC code
//! `------------------- model
//! ```

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ModelNumber, catalog};

const SUFFIX: usize = 5;
const REGION: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FirmwareVersion {
    pub raw: String,
    pub model: ModelNumber,
    /// `XXU`, `SQS` or, in a CSC version, the multi-CSC code such as `OXM`.
    pub region: String,
    pub bootloader: u8,
    pub major: char,
    pub year: Option<u16>,
    pub month: Option<u8>,
    pub build: char,
}

impl FirmwareVersion {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let raw = text.trim().to_ascii_uppercase();
        if !raw.is_ascii() || !(12..=18).contains(&raw.len()) {
            return None;
        }
        if !raw.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let (head, suffix) = raw.split_at(raw.len() - SUFFIX);
        let (model, region) = head.split_at(head.len() - REGION);
        let model = ModelNumber::parse(model)?;
        if !region.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        let mut chars = suffix.chars();
        let bootloader = revision_from_char(chars.next()?)?;
        let major = chars.next().filter(char::is_ascii_alphabetic)?;
        let year = chars.next().filter(char::is_ascii_alphabetic)?;
        let month = chars.next().filter(|c| ('A'..='L').contains(c))?;
        let build = chars.next()?;
        Some(Self {
            region: region.to_owned(),
            bootloader,
            major,
            year: year_from_letter(year),
            month: Some(month as u8 - b'A' + 1),
            build,
            model,
            raw,
        })
    }

    /// Finds the first version string among the `_`-separated parts of a name.
    #[must_use]
    pub fn find_in(text: &str) -> Option<Self> {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(Self::parse)
    }

    /// `2023-11`
    #[must_use]
    pub fn build_month(&self) -> Option<String> {
        Some(format!("{}-{:02}", self.year?, self.month?))
    }

    /// Sorts by update, ignoring model and region. `None` when either date is unknown.
    #[must_use]
    pub fn is_older_than(&self, other: &Self) -> Option<bool> {
        let key = |v: &Self| Some((v.major, v.year?, v.month?, v.build));
        Some(key(self)? < key(other)?)
    }

    /// True when both strings describe the same update for the same model. AP,
    /// BL and CSC share this suffix; CP often lags behind on purpose.
    #[must_use]
    pub fn same_release(&self, other: &Self) -> bool {
        self.model == other.model && self.suffix() == other.suffix()
    }

    /// `3BWK5`
    #[must_use]
    pub fn suffix(&self) -> &str {
        &self.raw[self.raw.len() - SUFFIX..]
    }
}

/// The model in a version from before 2015, such as `I9300XXUGNB5`.
///
/// Those have no bootloader revision and no fixed length, so only the model is
/// taken from them, and only when it is in the built-in list.
#[must_use]
pub fn model_in_old_version(text: &str) -> Option<ModelNumber> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|part| {
            let part = part.to_ascii_uppercase();
            // Region, update and date: `XXEMG4` or `XXUGNB5`.
            (6..=8).rev().find_map(|tail| {
                let (model, rest) = part.split_at_checked(part.len().checked_sub(tail)?)?;
                let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
                (letters >= 4 && rest.ends_with(|c: char| c.is_ascii_digit()))
                    .then(|| catalog::find(model))
                    .flatten()
                    .and_then(|known| ModelNumber::parse(known.number))
            })
        })
}

impl fmt::Display for FirmwareVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// Revisions run 1 to 9 and then continue with letters, A being 10.
fn revision_from_char(c: char) -> Option<u8> {
    c.to_digit(36).and_then(|d| u8::try_from(d).ok())
}

/// A is 2001, which puts Z at 2026. What follows Z has not been observed, so
/// implausibly early letters are reported as unknown instead of guessed.
fn year_from_letter(c: char) -> Option<u16> {
    let year = 2001 + u16::from(c as u8 - b'A');
    (year >= 2009).then_some(year)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_global_build() {
        let v = FirmwareVersion::parse("S918BXXU3BWK5").unwrap();
        assert_eq!(v.model.as_str(), "SM-S918B");
        assert_eq!(v.region, "XXU");
        assert_eq!(v.bootloader, 3);
        assert_eq!(v.major, 'B');
        assert_eq!(v.build_month().as_deref(), Some("2023-11"));
        assert_eq!(v.build, '5');
    }

    #[test]
    fn splits_csc_and_american_builds() {
        let csc = FirmwareVersion::parse("S918BOXM3BWK5").unwrap();
        assert_eq!((csc.region.as_str(), csc.bootloader), ("OXM", 3));
        let us = FirmwareVersion::parse("G991U1UEUAGXK2").unwrap();
        assert_eq!((us.model.as_str(), us.bootloader), ("SM-G991U1", 10));
    }

    #[test]
    fn rejects_noise() {
        for text in [
            "",
            "MQB71553456",
            "S918BXXU3BWZ5",
            "S918B",
            "S918BXXU3B-K5",
            "REV00",
            "ééééééééééééé",
        ] {
            assert!(FirmwareVersion::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn finds_a_version_inside_a_file_name() {
        let name = "AP_S918BXXU3BWK5_S918BXXU3BWK5_MQB71553456_REV00_user_low_ship_MULTI_CERT_meta_OS14.tar.md5";
        assert_eq!(FirmwareVersion::find_in(name).unwrap().raw, "S918BXXU3BWK5");
    }

    #[test]
    fn orders_updates_and_groups_releases() {
        let old = FirmwareVersion::parse("S918BXXU3BWK5").unwrap();
        let new = FirmwareVersion::parse("S918BXXU4CXA1").unwrap();
        let csc = FirmwareVersion::parse("S918BOXM3BWK5").unwrap();
        assert_eq!(old.is_older_than(&new), Some(true));
        assert_eq!(new.is_older_than(&old), Some(false));
        assert!(old.same_release(&csc));
        assert!(!old.same_release(&new));
    }

    #[test]
    fn an_old_version_still_names_the_model() {
        for (text, model) in [
            ("I9300XXUGNB5_I9300ZTOGNB1_ZTO.tar.md5", "GT-I9300"),
            ("I9300XXEMG4", "GT-I9300"),
            ("KIES_HOME_I9505XXUHPK2_I9505ZTOHPL1.tar.md5", "GT-I9505"),
        ] {
            assert!(FirmwareVersion::find_in(text).is_none(), "{text}");
            assert_eq!(model_in_old_version(text).unwrap().as_str(), model);
        }
        for text in ["twrp-3.7.0_9-0-i9300.img.tar", "backup.tar", ""] {
            assert!(model_in_old_version(text).is_none(), "{text}");
        }
    }

    #[test]
    fn an_unseen_year_letter_is_unknown_not_guessed() {
        let v = FirmwareVersion::parse("S918BXXU3BAK5").unwrap();
        assert_eq!(v.year, None);
        assert_eq!(v.build_month(), None);
    }
}
