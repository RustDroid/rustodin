//! The signer block Samsung appends to signed images and PITs.
//!
//! Rustodin reads the descriptive fields only. It does not verify the
//! signature: that is the bootloader's job, and showing a "valid" mark here
//! would be a false promise.

use rustodin_core::format::c_string;
use serde::Serialize;

pub const SIGNER_MAGIC: &[u8] = b"SignerVer";
/// Descriptive fields, without the signature that follows.
const INFO_LEN: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SignerInfo {
    pub revision: String,
    pub build_id: String,
    pub version: String,
    pub build_time: String,
    pub model: String,
    /// `usr` or `eng`.
    pub variant: String,
}

impl SignerInfo {
    /// Finds the last signer block in `data`.
    #[must_use]
    pub fn find(data: &[u8]) -> Option<Self> {
        let at = data
            .windows(SIGNER_MAGIC.len())
            .rposition(|w| w == SIGNER_MAGIC)?;
        Self::parse(data.get(at..at + INFO_LEN)?)
    }

    fn parse(raw: &[u8]) -> Option<Self> {
        let info = Self {
            revision: c_string(raw.get(..16)?),
            build_id: c_string(raw.get(16..32)?),
            version: c_string(raw.get(32..64)?),
            build_time: c_string(raw.get(64..80)?),
            model: c_string(raw.get(80..112)?),
            variant: c_string(raw.get(144..148)?),
        };
        // A stray magic in unrelated data yields unprintable fields.
        let readable = [&info.version, &info.model]
            .iter()
            .all(|s| !s.contains('\u{fffd}'));
        readable.then_some(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(version: &str, model: &str) -> Vec<u8> {
        let mut raw = vec![0u8; 512];
        raw[..11].copy_from_slice(b"SignerVer02");
        raw[16..24].copy_from_slice(b"71553456");
        raw[32..32 + version.len()].copy_from_slice(version.as_bytes());
        raw[64..78].copy_from_slice(b"20231115120000");
        raw[80..80 + model.len()].copy_from_slice(model.as_bytes());
        raw[144..147].copy_from_slice(b"usr");
        raw
    }

    #[test]
    fn reads_the_last_block() {
        let mut data = vec![0xAA; 1000];
        data.extend(block("S918BXXU2AWF1", "SM-S918B"));
        data.extend(block("S918BXXU3BWK5", "SM-S918B"));
        let info = SignerInfo::find(&data).unwrap();
        assert_eq!(info.version, "S918BXXU3BWK5");
        assert_eq!(info.model, "SM-S918B");
        assert_eq!(info.variant, "usr");
        assert_eq!(info.build_time, "20231115120000");
    }

    #[test]
    fn ignores_absent_truncated_and_garbage_blocks() {
        assert!(SignerInfo::find(b"nothing here").is_none());
        assert!(SignerInfo::find(&block("S918BXXU3BWK5", "SM-S918B")[..100]).is_none());
        let mut garbage = block("S918BXXU3BWK5", "SM-S918B");
        garbage[33] = 0x01;
        assert!(SignerInfo::find(&garbage).is_none());
    }
}
