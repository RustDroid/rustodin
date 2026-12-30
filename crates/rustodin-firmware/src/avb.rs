//! Android Verified Boot metadata.
//!
//! Property descriptors record the Android version, security patch and build
//! fingerprint of each partition. They are read for information only; the
//! signature is not checked here.

use std::collections::BTreeMap;

pub const FOOTER_LEN: usize = 64;
const HEADER_LEN: usize = 256;
const PROPERTY: u64 = 0;

/// Where the metadata sits inside an image that carries a footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FooterLocation {
    pub offset: u64,
    pub len: u64,
}

/// Reads the footer from the last bytes of an image.
#[must_use]
pub fn footer(tail: &[u8]) -> Option<FooterLocation> {
    let raw = tail.get(tail.len().checked_sub(FOOTER_LEN)?..)?;
    if !raw.starts_with(b"AVBf") {
        return None;
    }
    Some(FooterLocation {
        offset: be64(raw, 20)?,
        len: be64(raw, 28)?,
    })
}

/// Bytes that a vbmeta image says it has: the header and the two blocks after
/// it. A shorter image was cut.
#[must_use]
pub fn promised_len(vbmeta: &[u8]) -> Option<u64> {
    if !vbmeta.starts_with(b"AVB0") {
        return None;
    }
    (HEADER_LEN as u64)
        .checked_add(be64(vbmeta, 12)?)?
        .checked_add(be64(vbmeta, 20)?)
}

/// Whether the flags of a vbmeta image tell the bootloader to skip the checks
/// of the system, as patched images do. The rest of such an image is often just
/// as Samsung made it, signer block included.
#[must_use]
pub fn turns_verification_off(vbmeta: &[u8]) -> bool {
    const FLAGS: std::ops::Range<usize> = 120..124;
    vbmeta.starts_with(b"AVB0")
        && vbmeta
            .get(FLAGS)
            .is_some_and(|flags| flags.iter().any(|byte| *byte != 0))
}

/// Collects the property descriptors of a vbmeta block.
#[must_use]
pub fn properties(vbmeta: &[u8]) -> Option<BTreeMap<String, String>> {
    if !vbmeta.starts_with(b"AVB0") || vbmeta.len() < HEADER_LEN {
        return None;
    }
    let auth_len = be64(vbmeta, 12)?;
    let aux_len = be64(vbmeta, 20)?;
    let offset = be64(vbmeta, 96)?;
    let len = be64(vbmeta, 104)?;
    if offset.checked_add(len)? > aux_len {
        return None;
    }
    let start = usize::try_from(
        (HEADER_LEN as u64)
            .checked_add(auth_len)?
            .checked_add(offset)?,
    )
    .ok()?;
    let end = start.checked_add(usize::try_from(len).ok()?)?;
    let mut rest = vbmeta.get(start..end)?;

    let mut found = BTreeMap::new();
    while rest.len() >= 16 {
        let tag = be64(rest, 0)?;
        let body_len = usize::try_from(be64(rest, 8)?).ok()?;
        let body = rest.get(16..16usize.checked_add(body_len)?)?;
        if tag == PROPERTY
            && let Some((key, value)) = pair(body)
        {
            found.insert(key, value);
        }
        rest = &rest[16 + body_len..];
    }
    Some(found)
}

/// A property of the build, such as `security_patch`. `system` describes the
/// build as a whole, so it is asked first.
#[must_use]
pub fn property<'a>(properties: &'a BTreeMap<String, String>, suffix: &str) -> Option<&'a String> {
    ["system", "boot", "init_boot", "recovery", "vendor"]
        .iter()
        .find_map(|part| properties.get(&format!("com.android.build.{part}.{suffix}")))
}

#[must_use]
pub fn fingerprint(properties: &BTreeMap<String, String>) -> Option<Fingerprint> {
    Fingerprint::parse(property(properties, "fingerprint")?)
}

fn pair(body: &[u8]) -> Option<(String, String)> {
    let key_len = usize::try_from(be64(body, 0)?).ok()?;
    let value_len = usize::try_from(be64(body, 8)?).ok()?;
    let key_end = 16usize.checked_add(key_len)?;
    let value_start = key_end.checked_add(1)?;
    let key = std::str::from_utf8(body.get(16..key_end)?).ok()?;
    let value =
        std::str::from_utf8(body.get(value_start..value_start.checked_add(value_len)?)?).ok()?;
    let printable = |s: &str| s.chars().all(|c| !c.is_control());
    (printable(key) && printable(value)).then(|| (key.to_owned(), value.to_owned()))
}

fn be64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(
        data.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

/// The parts of an Android build fingerprint:
/// `brand/product/device:release/build id/incremental:type/tags`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub device: String,
    pub release: String,
    pub build_id: String,
    pub incremental: String,
    pub build_type: String,
}

impl Fingerprint {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut colon = text.split(':');
        let (left, middle, right) = (colon.next()?, colon.next()?, colon.next()?);
        let mut build = middle.split('/');
        Some(Self {
            device: left.rsplit('/').next()?.to_owned(),
            release: build.next()?.to_owned(),
            build_id: build.next()?.to_owned(),
            incremental: build.next()?.to_owned(),
            build_type: right.split('/').next()?.to_owned(),
        })
    }
}

/// Builds a vbmeta block holding only properties. For fixtures and tests.
#[must_use]
pub fn build_for_tests(properties: &[(&str, &str)]) -> Vec<u8> {
    let mut descriptors = Vec::new();
    for (key, value) in properties {
        let mut body = Vec::new();
        body.extend((key.len() as u64).to_be_bytes());
        body.extend((value.len() as u64).to_be_bytes());
        body.extend(key.bytes().chain([0]).chain(value.bytes()).chain([0]));
        body.resize(body.len().next_multiple_of(8), 0);
        descriptors.extend(PROPERTY.to_be_bytes());
        descriptors.extend((body.len() as u64).to_be_bytes());
        descriptors.extend(body);
    }
    let mut out = vec![0u8; HEADER_LEN];
    out[..4].copy_from_slice(b"AVB0");
    out[4..8].copy_from_slice(&1u32.to_be_bytes());
    out[20..28].copy_from_slice(&(descriptors.len() as u64).to_be_bytes());
    out[104..112].copy_from_slice(&(descriptors.len() as u64).to_be_bytes());
    out.extend(descriptors);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINGERPRINT: &str =
        "samsung/dm3qxxx/dm3q:14/UP1A.231005.007/S918BXXU3BWK5:user/release-keys";

    #[test]
    fn reads_properties() {
        let block = build_for_tests(&[
            ("com.android.build.system.security_patch", "2023-11-01"),
            ("com.android.build.system.fingerprint", FINGERPRINT),
        ]);
        let found = properties(&block).unwrap();
        assert_eq!(
            found["com.android.build.system.security_patch"],
            "2023-11-01"
        );
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_patched_image_is_told_by_its_flags() {
        let mut block = build_for_tests(&[("k", "v")]);
        assert!(!turns_verification_off(&block));
        block[123] = 3;
        assert!(turns_verification_off(&block));
        assert!(!turns_verification_off(&block[..123]), "cut");
        assert!(!turns_verification_off(&[1; 256]), "not a vbmeta");
    }

    #[test]
    fn splits_a_fingerprint() {
        let parts = Fingerprint::parse(FINGERPRINT).unwrap();
        assert_eq!(parts.device, "dm3q");
        assert_eq!(parts.release, "14");
        assert_eq!(parts.incremental, "S918BXXU3BWK5");
        assert_eq!(parts.build_type, "user");
        assert!(Fingerprint::parse("not a fingerprint").is_none());
    }

    #[test]
    fn hostile_lengths_are_refused() {
        let good = build_for_tests(&[("k", "v")]);
        for at in [12, 20, 96, 104, 256 + 8, 256 + 16, 256 + 24] {
            let mut bad = good.clone();
            bad[at..at + 8].copy_from_slice(&u64::MAX.to_be_bytes());
            // Must return, not panic or allocate. Any result is acceptable.
            let _ = properties(&bad);
        }
        assert!(properties(&good[..100]).is_none());
        let mut endless = good.clone();
        endless[12..20].copy_from_slice(&u64::MAX.to_be_bytes());
        assert_eq!(promised_len(&endless), None);
        assert_eq!(promised_len(&good), Some(good.len() as u64));
    }

    #[test]
    fn locates_metadata_through_the_footer() {
        let mut tail = vec![0u8; 200];
        let at = tail.len() - FOOTER_LEN;
        tail[at..at + 4].copy_from_slice(b"AVBf");
        tail[at + 20..at + 28].copy_from_slice(&4096u64.to_be_bytes());
        tail[at + 28..at + 36].copy_from_slice(&512u64.to_be_bytes());
        assert_eq!(
            footer(&tail),
            Some(FooterLocation {
                offset: 4096,
                len: 512
            })
        );
        assert_eq!(footer(&[0; 64]), None);
        assert_eq!(footer(&[0; 3]), None);
    }
}
