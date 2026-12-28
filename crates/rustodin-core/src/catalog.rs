//! Samsung models by number.
//!
//! The list comes from the one Google publishes for Google Play and is rebuilt
//! with `scripts/models.py`. It gives names to numbers. A number that is not in
//! it can still belong to a Samsung device, only newer or never certified.

use std::collections::HashMap;
use std::sync::OnceLock;

/// What comes before the hyphen in a number. `SM` is the current one. The others
/// are from before 2014.
pub(crate) const PREFIXES: [&str; 10] = [
    "SM", "GT", "SGH", "SCH", "SPH", "SHV", "SHW", "EK", "YP", "SMT",
];

/// One line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownModel {
    /// `SM-S918B`
    pub number: &'static str,
    /// `Galaxy S23 Ultra`, or empty when the list has no name.
    pub name: &'static str,
    /// `dm3q`, or several separated by commas.
    pub codename: &'static str,
}

struct Catalog {
    models: Vec<KnownModel>,
    /// By number in capital letters, with and without the prefix.
    index: HashMap<String, usize>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let models: Vec<KnownModel> = include_str!("../data/samsung-models.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let mut fields = line.split('\t');
                Some(KnownModel {
                    number: fields.next()?,
                    name: fields.next()?,
                    codename: fields.next()?,
                })
            })
            .collect();
        let mut index = HashMap::with_capacity(models.len() * 2);
        for (at, model) in models.iter().enumerate() {
            index.insert(model.number.to_ascii_uppercase(), at);
        }
        for (at, model) in models.iter().enumerate() {
            // A few short forms belong to two devices, such as SM-L710 and
            // SPH-L710. The current prefix wins, as it does for any other number.
            let short = short_form(model.number);
            if short.len() < 4 {
                continue;
            }
            if model.number.starts_with("SM-") {
                index.insert(short, at);
            } else {
                index.entry(short).or_insert(at);
            }
        }
        Catalog { models, index }
    })
}

/// The form used inside firmware versions: `S918B`, `I9300` or `SC01K`.
fn short_form(number: &str) -> String {
    let upper = number.to_ascii_uppercase();
    match upper.split_once('-') {
        // The prefix of the Japanese models stays, only the hyphen goes.
        Some(("SC", rest)) => format!("SC{rest}"),
        Some((prefix, rest)) if PREFIXES.contains(&prefix) => rest.to_owned(),
        _ => upper,
    }
}

/// Every known model, sorted by number.
#[must_use]
pub fn all() -> &'static [KnownModel] {
    &catalog().models
}

/// Finds `SM-S918B` or `S918B`, in capital letters or not.
#[must_use]
pub fn find(number: &str) -> Option<&'static KnownModel> {
    let catalog = catalog();
    let at = catalog.index.get(&number.to_ascii_uppercase())?;
    catalog.models.get(*at)
}

/// Models with the codename `r8q`, in capital letters or not.
pub fn by_codename(codename: &str) -> impl Iterator<Item = &'static KnownModel> {
    let codename = codename.trim().to_owned();
    all().iter().filter(move |model| {
        !codename.is_empty()
            && model
                .codename
                .split(',')
                .any(|known| known.trim().eq_ignore_ascii_case(&codename))
    })
}

/// The commercial name behind a codename: `Galaxy A72` for `a72q`.
///
/// Several names with the same beginning are told by it, as `r8q` belongs to
/// the `Galaxy S20 FE` and to the `Galaxy S20 FE 5G`. Unrelated ones are all
/// listed.
#[must_use]
pub fn name_of_codename(codename: &str) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    for model in by_codename(codename) {
        if !model.name.is_empty() && !names.contains(&model.name) {
            names.push(model.name);
        }
    }
    names.sort_by_key(|name| name.len());
    let first = *names.first()?;
    if names.iter().all(|name| name.starts_with(first)) {
        return Some(first.to_owned());
    }
    Some(names.join(" / "))
}

/// Models whose number, name or codename contains every word of `text`.
pub fn search(text: &str) -> impl Iterator<Item = &'static KnownModel> {
    let words: Vec<String> = text
        .to_ascii_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    all().iter().filter(move |model| {
        let line = format!("{} {} {}", model.number, model.name, model.codename);
        let line = line.to_ascii_lowercase();
        !words.is_empty() && words.iter().all(|word| line.contains(word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_complete_and_well_formed() {
        assert!(all().len() > 3000, "{}", all().len());
        for model in all() {
            assert!(!model.number.is_empty());
            assert_eq!(find(model.number), Some(model), "{model:?}");
        }
    }

    #[test]
    fn a_codename_gives_the_commercial_name() {
        for (codename, name) in [
            ("a72q", "Galaxy A72"),
            ("R8Q", "Galaxy S20 FE"),
            ("dm3q", "Galaxy S23 Ultra"),
        ] {
            assert_eq!(name_of_codename(codename).as_deref(), Some(name));
        }
        assert!(by_codename("r8q").any(|m| m.number == "SM-G780G"));
        for unknown in ["", " ", "redfin", "r8"] {
            assert_eq!(name_of_codename(unknown), None, "{unknown:?}");
        }
    }

    #[test]
    fn finds_every_generation() {
        for (text, number, name) in [
            ("SM-S918B", "SM-S918B", "Galaxy S23 Ultra"),
            ("s918b", "SM-S918B", "Galaxy S23 Ultra"),
            ("I9300", "GT-I9300", "Galaxy S3"),
            ("SC01K", "SC-01K", "Galaxy Note8"),
            ("G900A", "SM-G900A", "Galaxy S5"),
            ("galaxy nexus", "Galaxy Nexus", "Galaxy Nexus"),
        ] {
            let model = find(text).unwrap();
            assert_eq!((model.number, model.name), (number, name), "{text}");
        }
        assert_eq!(find("Pixel 9"), None);
        for text in ["", "J", "G1"] {
            assert_eq!(find(text), None, "{text} is too short to say anything");
        }
    }

    #[test]
    fn knows_every_galaxy_s20_fe() {
        for number in [
            "SM-G780F",
            "SM-G780G",
            "SM-G7810",
            "SM-G781B",
            "SM-G781N",
            "SM-G781U",
            "SM-G781U1",
            "SM-G781V",
            "SM-G781W",
        ] {
            let model = find(number).unwrap();
            assert!(model.name.starts_with("Galaxy S20 FE"), "{model:?}");
        }
    }

    #[test]
    fn searches_by_name_and_number() {
        assert!(search("s23 ultra").any(|m| m.number == "SM-S918B"));
        assert!(search("918b").all(|m| m.number.contains("918B")));
        assert_eq!(search("  ").count(), 0);
    }
}
