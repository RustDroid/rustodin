//! Decides which slot a package belongs to.
//!
//! The image names inside a package are decisive. The file name is supporting
//! evidence, and the only way to tell `CSC` from `HOME_CSC` for certain.

use rustodin_core::{Confidence, FirmwareKind, Source, Sourced};

const BL: &[&str] = &[
    "sboot.bin",
    "abl.elf",
    "abl.mbn",
    "aboot.mbn",
    "xbl.elf",
    "xbl_config.elf",
    "tz.mbn",
    "hyp.mbn",
    "aop.mbn",
    "cm.bin",
    "keystorage.bin",
    "up_param.bin",
    "param.bin",
    "uh.bin",
    "ldfw.img",
    "tzsw.img",
    "bl2.img",
    "harx.bin",
    "lk-verified.img",
    "preloader.img",
    "tee-verified.img",
    "storsec.mbn",
    "quest.fv",
    "tzar.mbn",
    "uefi_sec.mbn",
    "sbl1.mbn",
    "rpm.mbn",
];
const AP: &[&str] = &[
    "boot.img",
    "init_boot.img",
    "vendor_boot.img",
    "recovery.img",
    "dtbo.img",
    "super.img",
    "system.img",
    "vendor.img",
    "product.img",
    "odm.img",
    "system.img.ext4",
    "vendor.img.ext4",
    "metadata.img",
    "persist.img",
    "misc.bin",
];
const CP: &[&str] = &[
    "modem.bin",
    "modem.img",
    "modem_debug.bin",
    "NON-HLOS.bin",
    "md1img.img",
    "modem_5g.bin",
];
const CSC: &[&str] = &[
    "cache.img",
    "cache.img.ext4",
    "hidden.img",
    "hidden.img.ext4",
    "omr.img",
    "omr.img.ext4",
    "optics.img",
    "prism.img",
];
const USERDATA: &[&str] = &["userdata.img", "userdata.img.ext4"];
/// Images that accompany a single-partition package without defining it.
const NEUTRAL: &[&str] = &["vbmeta.img", "vbmeta_system.img"];

/// Name without folders and without a `.lz4` suffix.
#[must_use]
pub fn plain_name(name: &str) -> &str {
    let base = name.rsplit('/').next().unwrap_or(name);
    base.strip_suffix(".lz4").unwrap_or(base)
}

/// What the file name claims, by the conventions of stock packages.
#[must_use]
pub fn kind_from_file_name(file_name: &str) -> Option<FirmwareKind> {
    let upper = file_name.to_ascii_uppercase();
    let claims = [
        ("HOME_CSC", FirmwareKind::HomeCsc),
        ("CSC", FirmwareKind::Csc),
        ("USERDATA", FirmwareKind::UserData),
        ("BL", FirmwareKind::Bl),
        ("AP", FirmwareKind::Ap),
        ("CP", FirmwareKind::Cp),
    ];
    claims.into_iter().find_map(|(prefix, kind)| {
        let rest = upper.strip_prefix(prefix)?;
        rest.starts_with(['_', '-', '.', ' ']).then_some(kind)
    })
}

/// Classifies a package from the names of the images it holds.
#[must_use]
pub fn classify(file_name: &str, images: &[&str]) -> Sourced<FirmwareKind> {
    let plain: Vec<&str> = images.iter().map(|n| plain_name(n)).collect();
    let count = |list: &[&str]| plain.iter().filter(|n| list.contains(n)).count();
    let claimed = kind_from_file_name(file_name);
    let content = |kind, confidence| Sourced::new(kind, Source::FileContent, confidence);

    let defining: Vec<&&str> = plain.iter().filter(|n| !NEUTRAL.contains(n)).collect();
    if defining.len() == 1 && *defining[0] == "recovery.img" {
        return content(FirmwareKind::Recovery, Confidence::High);
    }
    if defining.is_empty() && !plain.is_empty() {
        return content(FirmwareKind::Vbmeta, Confidence::High);
    }
    let has_pit = plain
        .iter()
        .any(|n| n.to_ascii_lowercase().ends_with(".pit"));
    if plain.len() == 1 && has_pit {
        return content(FirmwareKind::Pit, Confidence::High);
    }

    let scores = [
        (FirmwareKind::Bl, count(BL)),
        (FirmwareKind::Ap, count(AP)),
        (FirmwareKind::Cp, count(CP)),
        (FirmwareKind::Csc, count(CSC)),
        (FirmwareKind::UserData, count(USERDATA)),
    ];
    // Old single-file packages mix everything; Odin loads those through AP.
    let best = scores
        .into_iter()
        .max_by_key(|(kind, score)| (*score, *kind == FirmwareKind::Ap));
    match best {
        Some((FirmwareKind::Csc, score)) if score > 0 => csc_flavor(claimed, has_pit),
        Some((kind, score)) if score > 0 => {
            let agrees = claimed.is_none_or(|c| c == kind);
            let clear = scores.iter().filter(|(_, s)| *s > 0).count() == 1;
            let confidence = if clear || agrees {
                Confidence::High
            } else {
                Confidence::Medium
            };
            content(kind, confidence)
        }
        _ => match claimed {
            Some(kind) => Sourced::new(kind, Source::FileName, Confidence::Low),
            None => content(FirmwareKind::Unknown, Confidence::Low),
        },
    }
}

/// Both flavors carry the same images. When in doubt the answer is `CSC`,
/// because that is the one that erases user data.
fn csc_flavor(claimed: Option<FirmwareKind>, has_pit: bool) -> Sourced<FirmwareKind> {
    match (claimed, has_pit) {
        (Some(FirmwareKind::HomeCsc), _) => {
            Sourced::new(FirmwareKind::HomeCsc, Source::FileName, Confidence::Medium)
        }
        (Some(FirmwareKind::Csc), _) | (_, true) => {
            Sourced::new(FirmwareKind::Csc, Source::FileContent, Confidence::High)
        }
        _ => Sourced::new(FirmwareKind::Csc, Source::FileContent, Confidence::Low),
    }
}

/// The multi-CSC code in names such as `CSC_OXM_S918BOXM3BWK5_...`.
#[must_use]
pub fn csc_code(file_name: &str) -> Option<String> {
    let upper = file_name.to_ascii_uppercase();
    let rest = upper
        .strip_prefix("HOME_")
        .unwrap_or(&upper)
        .strip_prefix("CSC_")?;
    let code = rest.split('_').next()?;
    (code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_beats_a_misleading_name() {
        let kind = classify(
            "AP_renamed.tar",
            &["sboot.bin.lz4", "cm.bin.lz4", "param.bin.lz4"],
        );
        assert_eq!(kind.value, FirmwareKind::Bl);
        assert_eq!(kind.source, Source::FileContent);
    }

    #[test]
    fn recognizes_each_slot_without_a_useful_name() {
        let cases: [(&[&str], FirmwareKind); 7] = [
            (
                &["abl.elf.lz4", "xbl.elf.lz4", "vbmeta.img.lz4"],
                FirmwareKind::Bl,
            ),
            (
                &["boot.img.lz4", "super.img.lz4", "vbmeta.img.lz4"],
                FirmwareKind::Ap,
            ),
            (&["modem.bin.lz4", "modem_debug.bin.lz4"], FirmwareKind::Cp),
            (
                &["cache.img.lz4", "optics.img.lz4", "prism.img.lz4"],
                FirmwareKind::Csc,
            ),
            (&["userdata.img.lz4"], FirmwareKind::UserData),
            (&["recovery.img", "vbmeta.img"], FirmwareKind::Recovery),
            (&["vbmeta.img"], FirmwareKind::Vbmeta),
        ];
        for (images, expected) in cases {
            assert_eq!(
                classify("firmware.tar", images).value,
                expected,
                "{images:?}"
            );
        }
    }

    #[test]
    fn an_ambiguous_csc_is_assumed_to_erase_data() {
        let images = ["cache.img.lz4", "omr.img.lz4"];
        let unnamed = classify("x.tar.md5", &images);
        assert_eq!(
            (unnamed.value, unnamed.confidence),
            (FirmwareKind::Csc, Confidence::Low)
        );
        let home = classify("HOME_CSC_OXM_S918BOXM3BWK5.tar.md5", &images);
        assert_eq!(
            (home.value, home.confidence),
            (FirmwareKind::HomeCsc, Confidence::Medium)
        );
        let with_pit = classify("x.tar", &["cache.img.lz4", "DM3Q.pit"]);
        assert_eq!(
            (with_pit.value, with_pit.confidence),
            (FirmwareKind::Csc, Confidence::High)
        );
    }

    #[test]
    fn unknown_content_falls_back_to_the_name_with_low_confidence() {
        let kind = classify("BL_S918B.tar", &["mystery.dat"]);
        assert_eq!(
            (kind.value, kind.confidence),
            (FirmwareKind::Bl, Confidence::Low)
        );
        assert_eq!(
            classify("holiday.tar", &["photo.jpg"]).value,
            FirmwareKind::Unknown
        );
    }

    #[test]
    fn name_prefixes_need_a_separator() {
        assert_eq!(kind_from_file_name("APPLE.tar"), None);
        assert_eq!(kind_from_file_name("ap_x.tar"), Some(FirmwareKind::Ap));
        assert_eq!(
            csc_code("HOME_CSC_OXM_S918BOXM3BWK5.tar.md5").as_deref(),
            Some("OXM")
        );
        assert_eq!(csc_code("AP_S918B.tar"), None);
    }
}
