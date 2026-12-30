//! Android boot image header (AOSP `bootimg.h`).

pub(crate) const PAGE_SIZES: std::ops::RangeInclusive<u64> = 2048..=65536;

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

/// Bytes that the header says the image has, without the padding at the end.
/// `None` when the header is not in one of the layouts of AOSP (`bootimg.h`,
/// `vendor_boot_img_hdr`). A shorter image was cut.
#[must_use]
pub fn promised_len(head: &[u8]) -> Option<u64> {
    // What is missing counts as zero, and the page of the header is still promised.
    let word = |at: usize| {
        let raw = head.get(at..at + 4).and_then(|raw| raw.try_into().ok());
        u64::from(raw.map_or(0, u32::from_le_bytes))
    };
    let (page, parts) = if head.starts_with(b"VNDRBOOT") {
        // Header, ramdisk and device tree. Version 4 added two parts.
        let mut parts = vec![word(2096), word(24), word(2100)];
        if word(8) >= 4 {
            parts.extend([word(2112), word(2124)]);
        }
        (word(12), parts)
    } else if !head.starts_with(b"ANDROID!") {
        return None;
    } else {
        match word(40) {
            // Header, kernel and ramdisk. The signature of version 4 is left
            // out, because not every tool keeps it.
            3 | 4 => (4096, vec![4096, word(8), word(12)]),
            version => {
                let page = word(36);
                // Header, kernel, ramdisk and second stage.
                let mut parts = vec![page, word(8), word(16), word(24)];
                if matches!(version, 1 | 2) {
                    parts.push(word(1632));
                }
                if version == 2 {
                    parts.push(word(1648));
                }
                (page, parts)
            }
        }
    };
    if !PAGE_SIZES.contains(&page) || !page.is_power_of_two() {
        return None;
    }
    // Every part begins on a page of its own.
    let (mut end, mut next) = (0, 0u64);
    for len in parts.into_iter().filter(|len| *len > 0) {
        end = next + len;
        next = end.next_multiple_of(page);
    }
    Some(end)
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

    fn with(size: usize, magic: &[u8], words: &[(usize, u32)]) -> Vec<u8> {
        let mut head = vec![0u8; size];
        head[..8].copy_from_slice(magic);
        for (at, value) in words {
            head[*at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        head
    }

    #[test]
    fn the_header_tells_how_long_the_image_is() {
        let boot = |words: &[(usize, u32)]| promised_len(&with(4096, b"ANDROID!", words));
        // One page of header, two of kernel and part of another.
        let old = [(8, 3000), (16, 100), (36, 2048)];
        assert_eq!(boot(&old), Some(3 * 2048 + 100));
        // Before version 1 that word was something else, such as a size.
        assert_eq!(boot(&[&old[..], &[(40, 900_000)]].concat()), Some(6244));
        let second = [&old[..], &[(40, 2), (24, 1), (1632, 2049), (1648, 7)]].concat();
        assert_eq!(boot(&second), Some(7 * 2048 + 7));
        assert_eq!(boot(&[(8, 5000), (12, 10), (40, 4)]), Some(3 * 4096 + 10));
        let cut = with(100, b"ANDROID!", &[(36, 2048), (40, 2)]);
        assert_eq!(promised_len(&cut), Some(2048));

        let vendor = [(8, 3), (12, 4096), (24, 5000), (2096, 2112), (2100, 9)];
        let vendor = |words: &[(usize, u32)]| {
            promised_len(&with(4096, b"VNDRBOOT", &[&vendor[..], words].concat()))
        };
        assert_eq!(vendor(&[]), Some(3 * 4096 + 9));
        let last = [(8, 4), (2112, 108), (2124, 50)];
        assert_eq!(vendor(&last), Some(5 * 4096 + 50));
    }

    #[test]
    fn unknown_layouts_promise_nothing() {
        assert_eq!(promised_len(b"ANDROID!"), None);
        assert_eq!(promised_len(&[0; 4096]), None);
        for page in [0, 1000, 3000, u32::MAX] {
            let head = with(4096, b"ANDROID!", &[(8, 3000), (36, page)]);
            assert_eq!(promised_len(&head), None, "{page}");
        }
        // Must return, not overflow.
        let mut head = vec![0xFF; 4096];
        head[..8].copy_from_slice(b"ANDROID!");
        head[36..44].copy_from_slice(&[0, 0, 1, 0, 2, 0, 0, 0]);
        assert!(promised_len(&head).is_some_and(|len| len > 5 * 0xFFFF_FFFF));
    }

    #[test]
    fn zero_means_not_recorded() {
        let info = BootInfo::parse(&header(4, 0)).unwrap();
        assert_eq!((info.os_version, info.patch_level), (None, None));
        assert!(BootInfo::parse(b"ANDROID!").is_none());
    }
}
