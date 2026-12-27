//! Explanations for each code, in each language.

use std::collections::HashMap;
use std::sync::OnceLock;

use rustodin_core::Lang;
use serde::Deserialize;

use crate::ErrorCode;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorText {
    pub name: String,
    pub what: String,
    pub causes: Vec<String>,
    pub fixes: Vec<String>,
}

type Texts = HashMap<String, ErrorText>;

pub(crate) fn parse(lang: Lang) -> Result<Texts, toml::de::Error> {
    toml::from_str(match lang {
        Lang::PtBr => include_str!("../../../locales/pt-BR/errors.toml"),
        Lang::EnUs => include_str!("../../../locales/en-US/errors.toml"),
    })
}

fn texts(lang: Lang) -> &'static Texts {
    static PT: OnceLock<Texts> = OnceLock::new();
    static EN: OnceLock<Texts> = OnceLock::new();
    let cell = match lang {
        Lang::PtBr => &PT,
        Lang::EnUs => &EN,
    };
    // Embedded files, parsed by a test; an empty table only loses the prose.
    cell.get_or_init(|| parse(lang).unwrap_or_default())
}

impl ErrorCode {
    #[must_use]
    pub fn text(self, lang: Lang) -> ErrorText {
        texts(lang)
            .get(self.as_str())
            .cloned()
            .unwrap_or_else(|| ErrorText {
                name: self.as_str().to_owned(),
                ..ErrorText::default()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_explained_in_every_language() {
        for lang in Lang::ALL {
            let texts = parse(lang).unwrap();
            for code in ErrorCode::ALL {
                let text = texts
                    .get(code.as_str())
                    .unwrap_or_else(|| panic!("{code} in {}", lang.tag()));
                assert!(!text.name.is_empty() && !text.what.is_empty(), "{code}");
                assert!(!text.causes.is_empty() && !text.fixes.is_empty(), "{code}");
            }
            assert_eq!(
                texts.len(),
                ErrorCode::ALL.len(),
                "extra codes in {}",
                lang.tag()
            );
        }
    }

    #[test]
    fn codes_are_unique_and_round_trip() {
        for (index, code) in ErrorCode::ALL.iter().enumerate() {
            assert_eq!(ErrorCode::parse(code.as_str()), Some(*code));
            assert!(
                ErrorCode::ALL[index + 1..]
                    .iter()
                    .all(|c| c.as_str() != code.as_str())
            );
        }
        assert_eq!(
            ErrorCode::parse("fw-boot-002"),
            Some(ErrorCode::FwBootOlder)
        );
        assert_eq!(ErrorCode::parse("FW-999"), None);
    }
}
