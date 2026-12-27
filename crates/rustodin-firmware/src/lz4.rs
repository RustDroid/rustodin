//! LZ4 frame header.
//!
//! Only the header is parsed here, to learn the decompressed size without
//! decoding. Decoding itself is done by `lz4_flex`.

pub const MAGIC: u32 = 0x184D_2204;
/// Magic, FLG, BD, content size, dictionary id and header checksum.
pub const MAX_HEADER: usize = 19;

/// Reads the decompressed size from a frame header. The outer `None` means the
/// data is not an LZ4 frame, the inner one that the size was not recorded.
#[must_use]
pub fn content_size(head: &[u8]) -> Option<Option<u64>> {
    if head.get(..4)? != MAGIC.to_le_bytes() {
        return None;
    }
    let flags = *head.get(4)?;
    if flags >> 6 != 1 {
        return None;
    }
    if flags & 0x08 == 0 {
        return Some(None);
    }
    let raw: [u8; 8] = head.get(6..14)?.try_into().ok()?;
    Some(Some(u64::from_le_bytes(raw)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lz4_flex::frame::{FrameEncoder, FrameInfo};
    use std::io::Write;

    #[test]
    fn reads_the_recorded_size() {
        let data = vec![7u8; 100_000];
        for size in [None, Some(100_000)] {
            let info = FrameInfo::new().content_size(size);
            let mut encoder = FrameEncoder::with_frame_info(info, Vec::new());
            encoder.write_all(&data).unwrap();
            // Without this, a single-block frame records its size on its own.
            encoder.flush().unwrap();
            assert_eq!(content_size(&encoder.finish().unwrap()), Some(size));
        }
    }

    #[test]
    fn rejects_other_data() {
        assert_eq!(content_size(b"ANDROID!"), None);
        assert_eq!(content_size(&[0x04, 0x22, 0x4D, 0x18]), None);
        assert_eq!(content_size(&[0x04, 0x22, 0x4D, 0x18, 0xFF, 0x40]), None);
    }
}
