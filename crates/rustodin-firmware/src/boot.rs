//! Android boot image header (AOSP `bootimg.h`).

/// The two facts Rustodin needs from a boot image.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BootInfo {
    pub header_version: u32,
    /// `14.0.0`, absent when the image does not record it.
    pub os_version: Option<String>,
    /// `2023-11`
    pub patch_level: Option<String>,
}

impl BootInfo {
    #[must_use]
    pub fn parse(head: &[u8]) -> Option<Self> {
        if !head.starts_with(b"ANDROID!") {
            return None;
        }
        let u32_at = |i: usize| -> Option<u32> {
            Some(u32::from_le_bytes(head.get(i..i + 4)?.try_into().ok()?))
        };
        // `header_version` sits at the same offset in every layout. In images
        // older than version 1 that word was used for something else.
        let declared = u32_at(40)?;
        let header_version = if declared <= 4 { declared } else { 0 };
        let packed = u32_at(if header_version >= 3 { 16 } else { 44 })?;
        let (version, patch) = unpack(packed);
        Some(Self {
            header_version,
            os_version: version,
            patch_level: patch,
        })
    }
}

/// Version in the top 21 bits, seven per component; patch level in the low 11,
/// as years since 2000 and month.
fn unpack(packed: u32) -> (Option<String>, Option<String>) {
    let version = packed >> 11;
    let (a, b, c) = (version >> 14 & 0x7f, version >> 7 & 0x7f, version & 0x7f);
    let (year, month) = (2000 + (packed >> 4 & 0x7f), packed & 0xf);
    (
        (a != 0).then(|| format!("{a}.{b}.{c}")),
        ((1..=12).contains(&month) && year > 2000).then(|| format!("{year}-{month:02}")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(version: u32, packed: u32) -> Vec<u8> {
        let mut head = vec![0u8; 64];
        head[..8].copy_from_slice(b"ANDROID!");
        head[40..44].copy_from_slice(&version.to_le_bytes());
        let at = if version >= 3 { 16 } else { 44 };
        head[at..at + 4].copy_from_slice(&packed.to_le_bytes());
        head
    }

    #[test]
    fn reads_both_layouts() {
        let packed = (14 << 14) << 11 | (23 << 4 | 11);
        for version in [0, 2, 3, 4] {
            let info = BootInfo::parse(&header(version, packed)).unwrap();
            assert_eq!(info.os_version.as_deref(), Some("14.0.0"), "v{version}");
            assert_eq!(info.patch_level.as_deref(), Some("2023-11"));
        }
    }

    #[test]
    fn zero_means_not_recorded() {
        let info = BootInfo::parse(&header(4, 0)).unwrap();
        assert_eq!((info.os_version, info.patch_level), (None, None));
        assert!(BootInfo::parse(b"ANDROID!").is_none());
    }
}
