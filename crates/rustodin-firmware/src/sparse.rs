//! Structural validation of Android sparse images.
//!
//! The format is defined by AOSP in `libsparse/sparse_format.h`. Rustodin sends
//! sparse images as they are, as Odin does, and only checks that the chunk
//! table is coherent before a flash.

use std::io::{self, Read};

pub const MAGIC: u32 = 0xED26_FF3A;
const HEADER: usize = 28;
const CHUNK_HEADER: usize = 12;

const RAW: u16 = 0xCAC1;
const FILL: u16 = 0xCAC2;
const DONT_CARE: u16 = 0xCAC3;
const CRC32: u16 = 0xCAC4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SparseHeader {
    pub block_size: u32,
    pub blocks: u32,
    pub chunks: u32,
    header_len: u16,
    chunk_header_len: u16,
}

impl SparseHeader {
    pub fn parse(head: &[u8]) -> Result<Self, String> {
        let head = head.get(..HEADER).ok_or("header is truncated")?;
        let u16_at = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
        let u32_at =
            |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
        if u32_at(0) != MAGIC {
            return Err("bad magic".into());
        }
        if u16_at(4) != 1 {
            return Err(format!("unsupported version {}", u16_at(4)));
        }
        let header = Self {
            header_len: u16_at(8),
            chunk_header_len: u16_at(10),
            block_size: u32_at(12),
            blocks: u32_at(16),
            chunks: u32_at(20),
        };
        if usize::from(header.header_len) < HEADER
            || usize::from(header.chunk_header_len) < CHUNK_HEADER
        {
            return Err("header sizes are too small".into());
        }
        if header.block_size == 0 || !header.block_size.is_multiple_of(4) {
            return Err(format!("invalid block size {}", header.block_size));
        }
        Ok(header)
    }

    /// Size of the partition data once expanded.
    #[must_use]
    pub fn expanded_len(&self) -> u64 {
        u64::from(self.block_size) * u64::from(self.blocks)
    }
}

/// Walks every chunk of a sparse image. Returns the header, or the reason the
/// image is incoherent.
pub fn validate(reader: &mut dyn Read) -> Result<SparseHeader, String> {
    let mut head = [0u8; HEADER];
    reader.read_exact(&mut head).map_err(|e| e.to_string())?;
    let header = SparseHeader::parse(&head)?;
    skip(reader, u64::from(header.header_len) - HEADER as u64)?;

    let mut blocks = 0u64;
    for index in 0..header.chunks {
        let mut raw = [0u8; CHUNK_HEADER];
        reader
            .read_exact(&mut raw)
            .map_err(|_| format!("chunk {index} is missing"))?;
        let kind = u16::from_le_bytes([raw[0], raw[1]]);
        let count = u64::from(u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]));
        let total = u64::from(u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]));
        let body = total
            .checked_sub(u64::from(header.chunk_header_len))
            .ok_or_else(|| format!("chunk {index} is smaller than its header"))?;
        let expected = match kind {
            RAW => count * u64::from(header.block_size),
            FILL | CRC32 => 4,
            DONT_CARE => 0,
            other => return Err(format!("chunk {index} has unknown type 0x{other:04x}")),
        };
        if body != expected {
            return Err(format!(
                "chunk {index} holds {body} bytes instead of {expected}"
            ));
        }
        skip(
            reader,
            u64::from(header.chunk_header_len) - CHUNK_HEADER as u64,
        )?;
        skip(reader, body).map_err(|_| format!("chunk {index} is truncated"))?;
        blocks += count;
    }
    if blocks != u64::from(header.blocks) {
        return Err(format!(
            "chunks cover {blocks} blocks instead of {}",
            header.blocks
        ));
    }
    Ok(header)
}

fn skip(reader: &mut dyn Read, len: u64) -> Result<(), String> {
    let copied = io::copy(&mut reader.take(len), &mut io::sink()).map_err(|e| e.to_string())?;
    if copied == len {
        Ok(())
    } else {
        Err(format!("{} bytes are missing", len - copied))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(chunks: &[(u16, u32, &[u8])], blocks: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(MAGIC.to_le_bytes());
        for value in [1u16, 0, 28, 12] {
            out.extend(value.to_le_bytes());
        }
        for value in [8u32, blocks, chunks.len() as u32, 0] {
            out.extend(value.to_le_bytes());
        }
        for (kind, count, body) in chunks {
            out.extend(kind.to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(count.to_le_bytes());
            out.extend((12 + body.len() as u32).to_le_bytes());
            out.extend(*body);
        }
        out
    }

    #[test]
    fn accepts_a_coherent_image() {
        let data = image(
            &[(RAW, 2, &[1; 16]), (FILL, 3, &[0; 4]), (DONT_CARE, 5, &[])],
            10,
        );
        let header = validate(&mut data.as_slice()).unwrap();
        assert_eq!(header.expanded_len(), 80);
    }

    #[test]
    fn rejects_incoherent_images() {
        let cases = [
            (image(&[(RAW, 2, &[1; 15])], 2), "instead of"),
            (image(&[(RAW, 2, &[1; 16])], 3), "cover"),
            (image(&[(0x1234, 1, &[])], 1), "unknown type"),
        ];
        for (data, reason) in cases {
            let error = validate(&mut data.as_slice()).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
        let mut cut = image(&[(RAW, 2, &[1; 16])], 2);
        cut.truncate(cut.len() - 1);
        assert!(validate(&mut cut.as_slice()).is_err());
    }

    #[test]
    fn a_huge_chunk_count_fails_instead_of_looping() {
        let mut data = image(&[], 0);
        data[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            validate(&mut data.as_slice())
                .unwrap_err()
                .contains("missing")
        );
    }
}
