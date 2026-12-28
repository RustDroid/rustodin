//! What a file says about the device it was made for, and whether that is the
//! device in hand.
//!
//! What is written inside a file decides. Its name is only a hint, because
//! people rename files. Codenames are compared through the built-in list, so
//! that `beyond1lte` and `beyond1` are the same Galaxy S10, and one that the
//! list does not know never blocks anything by itself.

use std::path::Path;

use rustodin_core::{
    DeviceFact, DeviceProfile, FirmwareVersion, ModelNumber, catalog, model_in_old_version,
};

/// Codenames shown before the rest is left out.
const SHOWN: usize = 4;

/// The device that files are compared with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub model: Option<ModelNumber>,
    /// What the device reports, and what the list has for its model.
    pub codenames: Vec<String>,
}

impl Target {
    /// `None` when the device did not say what it is.
    #[must_use]
    pub fn of(device: &DeviceProfile) -> Option<Self> {
        let model = device.model();
        let mut codenames = Vec::new();
        if let Some(reported) = device.text(DeviceFact::Codename) {
            split_codenames(reported, &mut codenames);
        }
        if let Some(model) = &model {
            designs_of(model, &mut codenames);
        }
        (model.is_some() || !codenames.is_empty()).then_some(Self { model, codenames })
    }

    /// `Galaxy S21 FE (r9q)`
    #[must_use]
    pub fn text(&self) -> String {
        described(&self.codenames, self.model.as_slice())
    }
}

/// What one image, one script or one name says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Evidence {
    /// Where it was read, such as `recovery.img`.
    pub place: String,
    pub codenames: Vec<String>,
    pub models: Vec<ModelNumber>,
    /// The file itself refuses every device that is not listed, so even a
    /// codename that nobody knows counts.
    pub exhaustive: bool,
}

impl Evidence {
    #[must_use]
    pub fn new(place: &str) -> Self {
        Self {
            place: place.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.codenames.is_empty() && self.models.is_empty()
    }

    /// The designs it is about: the codenames, or those of the models.
    fn designs(&self) -> Vec<String> {
        let mut found = self.codenames.clone();
        if found.is_empty() {
            for model in &self.models {
                designs_of(model, &mut found);
            }
        }
        found
    }

    fn kinship(&self, target: &Target) -> Option<Kinship> {
        let designs = self.designs();
        let closest = designs
            .iter()
            .flat_map(|made_for| target.codenames.iter().map(|own| kinship(made_for, own)))
            .min()?;
        let known = self.exhaustive || designs.iter().any(|name| is_known(name));
        (closest != Kinship::Other || known).then_some(closest)
    }

    /// `any_variant` says that the design is enough. That holds for custom
    /// images, which are built for a codename, and not for stock firmware.
    fn relation(&self, target: &Target, any_variant: bool) -> Option<Kinship> {
        let same_model = target
            .model
            .as_ref()
            .filter(|_| !self.models.is_empty())
            .map(|own| self.models.contains(own));
        match (same_model, self.kinship(target)) {
            (Some(true), _) => Some(Kinship::Same),
            (Some(false), Some(Kinship::Same)) if !any_variant => Some(Kinship::Variant),
            (Some(false), None) => Some(Kinship::Variant),
            (_, design) => design,
        }
    }

    fn text(&self) -> String {
        described(&self.codenames, &self.models)
    }
}

/// How far two devices are from each other, from the closest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kinship {
    Same,
    /// The same design in another region, or nothing but the model to compare.
    Variant,
    Other,
}

fn kinship(a: &str, b: &str) -> Kinship {
    let (a, b) = (canonical(a), canonical(b));
    // `heroqltetmo` and `heroqlteatt` are one design for two carriers.
    let design = |name: &str| {
        let at = name.find("lte").filter(|at| *at > 0)?;
        Some(name[..at].to_owned())
    };
    if a == b {
        Kinship::Same
    } else if design(&a).is_some_and(|a| design(&b).is_some_and(|b| a == b)) {
        Kinship::Variant
    } else {
        Kinship::Other
    }
}

/// The spelling of the list, when it has the codename in another form.
fn canonical(codename: &str) -> String {
    let name = codename.trim().to_ascii_lowercase();
    let listed = |name: &str| catalog::by_codename(name).next().is_some();
    if listed(&name) {
        return name;
    }
    // `beyond1lte` is `beyond1`. `r8qxx` is the product, not the device.
    ["xxx", "xx", "lte"]
        .iter()
        .find_map(|tail| name.strip_suffix(tail).filter(|stem| listed(stem)))
        .map_or(name.clone(), str::to_owned)
}

/// Whether a codename belongs to a Samsung device of the built-in list.
#[must_use]
pub fn is_known(codename: &str) -> bool {
    catalog::by_codename(&canonical(codename)).next().is_some()
}

fn add(found: &mut Vec<String>, name: &str) {
    if !name.is_empty() && !found.iter().any(|f| f.eq_ignore_ascii_case(name)) {
        found.push(name.to_owned());
    }
}

/// Codenames separated by commas or bars, as `pre-device` and the list have.
pub(crate) fn split_codenames(text: &str, found: &mut Vec<String>) {
    for name in text.split([',', '|']) {
        add(found, name.trim());
    }
}

fn designs_of(model: &ModelNumber, found: &mut Vec<String>) {
    if let Some(known) = catalog::find(model.as_str()) {
        split_codenames(known.codename, found);
    }
}

/// `Galaxy S20 FE (r8q)`, or the numbers when there is no codename.
fn described(codenames: &[String], models: &[ModelNumber]) -> String {
    let mut seen = Vec::new();
    let mut names = Vec::new();
    for codename in codenames {
        let spelled = canonical(codename);
        if seen.contains(&spelled) {
            continue;
        }
        names.push(match catalog::name_of_codename(&spelled) {
            Some(name) => format!("{name} ({codename})"),
            None => codename.clone(),
        });
        seen.push(spelled);
    }
    if names.is_empty() {
        names.extend(models.iter().map(|model| match model.name() {
            Some(name) => format!("{name} ({model})"),
            None => model.to_string(),
        }));
    }
    if names.len() > SHOWN {
        names.truncate(SHOWN);
        names.push("…".to_owned());
    }
    names.join(", ")
}

/// Everything a file says about the device it is for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    /// Read inside the file, one entry for each place that says something.
    pub inside: Vec<Evidence>,
    /// Read in the name of the file.
    pub named: Evidence,
}

impl Origin {
    #[must_use]
    pub fn named(path: &Path) -> Self {
        Self {
            inside: Vec::new(),
            named: hints(path),
        }
    }

    pub(crate) fn learn(&mut self, evidence: Evidence) {
        if !evidence.is_empty() {
            self.inside.push(evidence);
        }
    }

    /// The first codename read inside the file that the list knows.
    #[must_use]
    pub fn codename(&self) -> Option<&str> {
        self.inside
            .iter()
            .flat_map(|evidence| &evidence.codenames)
            .find(|name| is_known(name))
            .map(String::as_str)
    }

    /// Compares the file with the device. One image for another device is
    /// enough to call the whole file wrong.
    #[must_use]
    pub fn fit(&self, target: &Target, any_variant: bool) -> Fit {
        let inside = self
            .inside
            .iter()
            .filter_map(|evidence| evidence.relation(target, any_variant))
            .max();
        match inside.or_else(|| self.named.relation(target, any_variant)) {
            None => Fit::Unknown,
            Some(Kinship::Variant) => Fit::OtherVariant,
            Some(Kinship::Same) if inside.is_some() => Fit::Matches,
            Some(Kinship::Same) => Fit::Named,
            Some(Kinship::Other) if inside.is_some() => Fit::OtherDevice,
            Some(Kinship::Other) => Fit::Doubtful,
        }
    }

    /// What disagrees with the device the most, or the first thing that says
    /// anything when there is no device.
    fn telling(&self, target: Option<&Target>) -> &Evidence {
        let worst = target.and_then(|target| {
            self.inside
                .iter()
                .find(|evidence| evidence.relation(target, true) == Some(Kinship::Other))
        });
        let known = |e: &&Evidence| e.exhaustive || e.designs().iter().any(|name| is_known(name));
        worst
            .or_else(|| self.inside.iter().find(known))
            .or_else(|| Some(&self.named).filter(known))
            .or_else(|| self.inside.first())
            .unwrap_or(&self.named)
    }

    /// The devices it was made for, with commercial names. Empty when the file
    /// does not say.
    #[must_use]
    pub fn made_for(&self, target: Option<&Target>) -> String {
        self.telling(target).text()
    }

    /// Where that is written: the name of an image, or of the file.
    #[must_use]
    pub fn place(&self, target: Option<&Target>) -> &str {
        &self.telling(target).place
    }

    /// Whether both are about one design, so that they are likely parts of the
    /// same firmware.
    #[must_use]
    pub fn relates_to(&self, other: &Self) -> bool {
        let designs = |origin: &Self| -> Vec<String> {
            let all = origin.inside.iter().chain([&origin.named]);
            all.flat_map(Evidence::designs).collect()
        };
        let theirs = designs(other);
        designs(self)
            .iter()
            .any(|a| theirs.iter().any(|b| kinship(a, b) == Kinship::Same))
    }
}

/// Whether a file is for a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The file names this device.
    Matches,
    /// Only the name of the file does.
    Named,
    /// Neither the file nor the device says enough.
    Unknown,
    /// Another model number with the same design, or one that cannot be
    /// compared in any other way.
    OtherVariant,
    /// The name of the file is about another device.
    Doubtful,
    /// The file was made for other devices and not for this one.
    OtherDevice,
}

impl Fit {
    pub const ALL: [Self; 6] = [
        Self::Matches,
        Self::Named,
        Self::Unknown,
        Self::OtherVariant,
        Self::Doubtful,
        Self::OtherDevice,
    ];

    /// Translation key of a sentence. It takes `devices`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Matches => "fit.matches",
            Self::Named => "fit.named",
            Self::Unknown => "fit.unknown",
            Self::OtherVariant => "fit.other_variant",
            Self::Doubtful => "fit.doubtful",
            Self::OtherDevice => "fit.other_device",
        }
    }
}

/// Codenames and model numbers of Samsung devices in the name of a file.
fn hints(path: &Path) -> Evidence {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut found = Evidence::new(&name);
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        if looks_like_codename(word) && is_known(word) {
            add(&mut found.codenames, &word.to_ascii_lowercase());
        }
        if looks_like_model(word) && catalog::find(word).is_some() {
            learn_model(&mut found, ModelNumber::parse(word));
        }
    }
    let version = FirmwareVersion::find_in(&name).map(|version| version.model);
    let version = version.or_else(|| model_in_old_version(&name));
    learn_model(&mut found, version);
    found
}

fn learn_model(evidence: &mut Evidence, model: Option<ModelNumber>) {
    if let Some(model) = model.filter(|m| !evidence.models.contains(m)) {
        evidence.models.push(model);
    }
}

/// Whether a word can only be a codename. `a14` is one, and it is also how
/// people write Android 14. `golden` and `victory` are just words.
fn looks_like_codename(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    let android = word
        .strip_prefix('a')
        .is_some_and(|version| version.len() == 2 && version.starts_with('1'));
    let digits = word.contains(|c: char| c.is_ascii_digit());
    let letters = word.starts_with(|c: char| c.is_ascii_alphabetic());
    let family = word.contains("lte") || word.ends_with("wifi");
    letters && word.len() >= 3 && !android && (digits || family)
}

/// `G780G`, but not `R11` or `S23`.
fn looks_like_model(word: &str) -> bool {
    let letters = word.bytes().take_while(u8::is_ascii_alphabetic).count();
    word.len() >= 5 && (1..=3).contains(&letters)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(model: &str, codename: &str) -> Target {
        let mut codenames = Vec::new();
        split_codenames(codename, &mut codenames);
        Target {
            model: ModelNumber::parse(model),
            codenames,
        }
    }

    fn inside(codenames: &[&str], models: &[&str]) -> Origin {
        let mut origin = Origin::default();
        origin.learn(Evidence {
            place: "recovery.img".into(),
            codenames: codenames.iter().map(|c| (*c).to_owned()).collect(),
            models: models
                .iter()
                .filter_map(|m| ModelNumber::parse(m))
                .collect(),
            exhaustive: false,
        });
        origin
    }

    fn named(name: &str) -> Origin {
        Origin::named(Path::new(name))
    }

    #[test]
    fn a_file_for_another_phone_is_told_by_what_is_inside() {
        let s21_fe = device("", "r9q");
        for any_variant in [true, false] {
            let fit = inside(&["r8q"], &[]).fit(&s21_fe, any_variant);
            assert_eq!(fit, Fit::OtherDevice);
            let fit = inside(&["r9q"], &[]).fit(&s21_fe, any_variant);
            assert_eq!(fit, Fit::Matches);
        }
        // The model is enough, because the list knows its codename.
        let fit = inside(&[], &["SM-G780G"]).fit(&s21_fe, false);
        assert_eq!(fit, Fit::OtherDevice);
        let origin = inside(&["r8q"], &[]);
        assert_eq!(origin.made_for(Some(&s21_fe)), "Galaxy S20 FE (r8q)");
        assert_eq!(origin.place(Some(&s21_fe)), "recovery.img");
        assert!(s21_fe.text().contains("(r9q)"), "{}", s21_fe.text());
    }

    #[test]
    fn stock_firmware_needs_the_exact_model_and_custom_images_the_design() {
        let american = device("SM-S918U", "dm3q");
        let stock = inside(&["dm3q"], &["SM-S918B"]);
        assert_eq!(stock.fit(&american, false), Fit::OtherVariant);
        assert_eq!(stock.fit(&american, true), Fit::Matches);
        let global = device("SM-S918B", "dm3q");
        assert_eq!(stock.fit(&global, false), Fit::Matches);
        // Models that nobody knows are compared, but not turned into designs.
        let sample = inside(&["simdev"], &["SM-T000X"]);
        let fit = sample.fit(&device("SM-T000Y", "simdev"), false);
        assert_eq!(fit, Fit::OtherVariant);
        assert_eq!(
            sample.fit(&device("SM-T000Y", ""), false),
            Fit::OtherVariant
        );
    }

    #[test]
    fn one_wrong_image_makes_the_whole_file_wrong() {
        let mut origin = inside(&["r9q"], &[]);
        origin.learn(Evidence {
            place: "vbmeta.img".into(),
            codenames: vec!["r8q".into()],
            ..Evidence::default()
        });
        let own = device("", "r9q");
        assert_eq!(origin.fit(&own, true), Fit::OtherDevice);
        assert_eq!(origin.place(Some(&own)), "vbmeta.img");
        assert_eq!(origin.made_for(Some(&own)), "Galaxy S20 FE (r8q)");
    }

    #[test]
    fn spellings_of_one_device_are_one_device() {
        for (made_for, own, expected) in [
            ("beyond1lte", "beyond1", Fit::Matches),
            ("r8qxx", "R8Q", Fit::Matches),
            ("beyond1q", "beyond1", Fit::OtherDevice),
            ("heroqltetmo", "heroqlteatt", Fit::OtherVariant),
            // Different phones that differ only by the ending.
            ("m20lte", "m20", Fit::OtherDevice),
        ] {
            let fit = inside(&[made_for], &[]).fit(&device("", own), true);
            assert_eq!(fit, expected, "{made_for} on {own}");
        }
    }

    #[test]
    fn an_unknown_codename_blocks_nothing_unless_the_file_insists() {
        let own = device("SM-G780G", "r8q");
        for name in ["generic_arm64", "qssi", "redfin"] {
            let mut origin = inside(&[name], &[]);
            assert_eq!(origin.fit(&own, true), Fit::Unknown, "{name}");
            origin.inside[0].exhaustive = true;
            assert_eq!(origin.fit(&own, true), Fit::OtherDevice, "{name}");
        }
        assert_eq!(Origin::default().fit(&own, true), Fit::Unknown);
        let unknown = Target::default();
        assert_eq!(inside(&["r8q"], &[]).fit(&unknown, true), Fit::Unknown);
    }

    #[test]
    fn the_name_of_the_file_is_only_a_hint() {
        let own = device("SM-G780G", "r8q");
        for (name, expected) in [
            ("OrangeFox-R11.1_4-Unofficial-r8q.img", Fit::Named),
            ("OrangeFox-R11.1_4-Unofficial-r9q.img", Fit::Doubtful),
            ("vbmeta_disabled_G990B.tar", Fit::Doubtful),
            ("twrp-3.7.1_12-0-beyond1lte.img", Fit::Doubtful),
            ("twrp-3.7.0-a51.img", Fit::Doubtful),
            ("TWRP_SM-G780G.tar.md5", Fit::Named),
            ("HOME_CSC_OXM_G780GOXM5EWK1_MULTI_CERT.tar.md5", Fit::Named),
            // One UI and Android versions, dates and names of projects.
            ("lineage-21.0-a14-20240105-golden.zip", Fit::Unknown),
            ("ofox-R12.1-S23-v2.img", Fit::Unknown),
            ("vbmeta.img", Fit::Unknown),
        ] {
            assert_eq!(named(name).fit(&own, true), expected, "{name}");
        }
        // What is inside wins.
        let mut origin = named("recovery-r9q.img");
        origin.learn(inside(&["r8q"], &[]).inside.remove(0));
        assert_eq!(origin.fit(&own, true), Fit::Matches);
    }

    #[test]
    fn parts_of_one_firmware_are_recognized() {
        let bl = inside(&["dm3q"], &["SM-S918B"]);
        let csc = named("CSC_OXM_S918BOXM3BWK5_MULTI_CERT.tar.md5");
        assert!(csc.relates_to(&bl));
        assert!(!csc.relates_to(&inside(&["r8q"], &[])));
    }

    #[test]
    fn long_lists_are_cut() {
        let names = ["r8q", "r9q", "a72q", "dm3q", "dm1q", "dm2q"];
        let text = inside(&names, &[]).made_for(None);
        assert!(text.ends_with(", …"), "{text}");
        assert_eq!(text.matches("Galaxy").count(), SHOWN, "{text}");
    }
}
