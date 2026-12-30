//! Interface translations, compiled into the binary.
//!
//! Files in `locales/<language>/` are flat TOML tables. A missing key falls
//! back to English and then to the key itself, so a gap is visible instead of
//! silent. `scripts/check_locales.py` fails CI when the languages diverge.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Lang {
    #[serde(rename = "pt-BR")]
    PtBr,
    #[default]
    #[serde(rename = "en-US")]
    EnUs,
}

type Table = HashMap<String, String>;

macro_rules! embedded {
    ($tag:literal) => {
        load(&[
            include_str!(concat!("../../../locales/", $tag, "/ui.toml")),
            include_str!(concat!("../../../locales/", $tag, "/gui.toml")),
            include_str!(concat!("../../../locales/", $tag, "/cli.toml")),
        ])
    };
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::EnUs, Self::PtBr];

    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
        }
    }

    /// The language's own name.
    #[must_use]
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::PtBr => "Português (Brasil)",
            Self::EnUs => "English",
        }
    }

    /// Accepts tags such as `pt_BR.UTF-8`, `pt` or `en-GB`.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let tag = tag.to_ascii_lowercase();
        match tag.get(..2)? {
            "pt" => Some(Self::PtBr),
            "en" => Some(Self::EnUs),
            _ => None,
        }
    }

    /// The language of the system, English when it is not supported.
    #[must_use]
    pub fn from_environment() -> Self {
        sys_locale::get_locales()
            .find_map(|tag| Self::from_tag(&tag))
            .unwrap_or_default()
    }

    fn table(self) -> &'static Table {
        static PT: OnceLock<Table> = OnceLock::new();
        static EN: OnceLock<Table> = OnceLock::new();
        match self {
            Self::PtBr => PT.get_or_init(|| embedded!("pt-BR")),
            Self::EnUs => EN.get_or_init(|| embedded!("en-US")),
        }
    }

    /// Looks a key up, falling back to English and then to the key.
    #[must_use]
    pub fn t(self, key: &str) -> &'static str {
        if let Some(text) = self
            .table()
            .get(key)
            .or_else(|| Self::EnUs.table().get(key))
        {
            return text;
        }
        missing(key)
    }

    /// Like [`Lang::t`], replacing `{name}` placeholders.
    #[must_use]
    pub fn tf(self, key: &str, args: &[(&str, &str)]) -> String {
        let values: Vec<(&str, String)> = args
            .iter()
            .map(|(name, value)| (*name, self.size(value)))
            .collect();
        let args: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        fill(self.t(key), &args)
    }

    /// A number of bytes: `6.4 GB`, or `6,4 GB` in Portuguese.
    #[must_use]
    pub fn bytes(self, count: u64) -> String {
        self.size(&crate::format::bytes(count))
    }

    /// Uses the decimal mark of the language when `value` is a size. Any other
    /// value, such as a version, stays as it is.
    fn size(self, value: &str) -> String {
        let is_size = value.split_once(' ').is_some_and(|(number, unit)| {
            number.parse::<f64>().is_ok() && matches!(unit, "KB" | "MB" | "GB" | "TB")
        });
        if self == Self::PtBr && is_size {
            value.replace('.', ",")
        } else {
            value.to_owned()
        }
    }

    #[must_use]
    pub fn has(self, key: &str) -> bool {
        self.table().contains_key(key)
    }

    /// Every key, for the consistency tests.
    #[must_use]
    pub fn keys(self) -> Vec<&'static str> {
        self.table().keys().map(String::as_str).collect()
    }
}

/// Replaces `{name}` placeholders in one pass, so that a value containing
/// braces is never expanded again.
#[must_use]
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let Some(end) = tail.find('}') else {
            out.push_str(tail);
            return out;
        };
        match args.iter().find(|(name, _)| *name == &tail[1..end]) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn load(files: &[&str]) -> Table {
    let mut table = Table::new();
    for text in files {
        // The files are embedded at build time and parsed by a test, so a failure
        // here cannot reach users. Falling back to keys keeps the app usable anyway.
        let nested: toml::Table = toml::from_str(text).unwrap_or_default();
        flatten("", &nested, &mut table);
    }
    table
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut Table) {
    for (key, value) in table {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            toml::Value::Table(inner) => flatten(&path, inner, out),
            toml::Value::String(text) => {
                out.insert(path, text.clone());
            }
            other => {
                out.insert(path, other.to_string());
            }
        }
    }
}

/// Returns the key as `&'static str`. The set of missing keys is tiny and
/// bounded by the program text, so each one is stored once.
fn missing(key: &str) -> &'static str {
    use std::sync::Mutex;
    static MISSING: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let Ok(mut guard) = MISSING.lock() else {
        return "?";
    };
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(known) = map.get(key) {
        return known;
    }
    let leaked: &'static str = Box::leak(key.to_owned().into_boxed_str());
    map.insert(key.to_owned(), leaked);
    leaked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppState, Confidence, ConnectionMode, DeviceFact, FirmwareFact};

    #[test]
    fn both_languages_have_the_same_keys_and_placeholders() {
        let mut english = Lang::EnUs.keys();
        let mut portuguese = Lang::PtBr.keys();
        english.sort_unstable();
        portuguese.sort_unstable();
        for prefix in ["state.", "gui.", "cli."] {
            assert!(
                english.iter().any(|k| k.starts_with(prefix)),
                "{prefix} did not parse"
            );
        }
        assert_eq!(english, portuguese);
        for key in english {
            assert_eq!(
                placeholders(Lang::EnUs.t(key)),
                placeholders(Lang::PtBr.t(key)),
                "{key}"
            );
        }
    }

    #[test]
    fn sizes_use_the_decimal_mark_of_the_language() {
        assert_eq!(Lang::EnUs.bytes(1536), "1.5 KB");
        assert_eq!(Lang::PtBr.bytes(1536), "1,5 KB");
        assert_eq!(Lang::PtBr.size("1.5 KB"), "1,5 KB");
        for other in ["S918BXXU1AWA1", "1.5", "Android 14.0 GB", "0.1.0 MB"] {
            assert_eq!(Lang::PtBr.size(other), other);
        }
    }

    fn placeholders(text: &str) -> Vec<&str> {
        let mut found: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(n, _)| n))
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn every_enum_label_is_translated() {
        let states = AppState::ALL.iter().map(|s| s.key());
        let device = DeviceFact::ALL.iter().map(|f| f.key());
        let firmware = FirmwareFact::ALL.iter().map(|f| f.key());
        let confidence =
            [Confidence::Low, Confidence::Medium, Confidence::High].map(Confidence::key);
        let modes = [
            ConnectionMode::Disconnected,
            ConnectionMode::Download,
            ConnectionMode::AdbWaiting,
            ConnectionMode::Other,
        ]
        .map(ConnectionMode::key);
        for key in states
            .chain(device)
            .chain(firmware)
            .chain(confidence)
            .chain(modes)
        {
            assert!(Lang::EnUs.has(key), "missing {key}");
        }
    }

    #[test]
    fn placeholders_are_filled_once() {
        assert_eq!(
            fill("{a} and {b}", &[("a", "{b}"), ("b", "2")]),
            "{b} and 2"
        );
        assert_eq!(fill("{unknown} {", &[]), "{unknown} {");
    }

    #[test]
    fn missing_keys_are_visible() {
        assert_eq!(Lang::PtBr.t("no.such.key"), "no.such.key");
    }

    #[test]
    fn detects_system_tags() {
        assert_eq!(Lang::from_tag("pt_BR.UTF-8"), Some(Lang::PtBr));
        assert_eq!(Lang::from_tag("en-GB"), Some(Lang::EnUs));
        assert_eq!(Lang::from_tag("C"), None);
    }
}
