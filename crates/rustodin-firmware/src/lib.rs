//! Identifies, verifies and reads Samsung firmware packages.
//!
//! Every input is treated as hostile. Archives are never unpacked as a whole;
//! images are streamed from inside their package with bounded buffers, so the
//! size of a package does not affect memory use.

pub mod avb;
pub mod boot;
pub mod classify;
pub mod detect;
pub mod error;
pub mod footer;
pub mod hash;
pub mod job;
pub mod lz4;
pub mod origin;
pub mod ota;
pub mod package;
pub mod ramdisk;
pub mod reader;
pub mod scan;
pub mod set;
pub mod sparse;
pub mod zipped;

pub use detect::Format;
pub use error::FirmwareError;
pub use job::Job;
pub use origin::{Fit, Origin, Target};
pub use ota::OtaPackage;
pub use package::{Compression, Image, Integrity, Notice, Package};
pub use ramdisk::Ramdisk;
pub use reader::ImageReader;
pub use set::FirmwareSet;

/// Limits applied to untrusted input.
pub mod limits {
    /// Entries in one archive. Stock packages have fewer than 60.
    pub const MAX_ENTRIES: usize = 4096;
    /// Largest decompressed image. The biggest stock image is `super.img`.
    pub const MAX_IMAGE: u64 = 64 * 1024 * 1024 * 1024;
    /// Largest image that is decoded just to look for metadata.
    pub const MAX_PROBE: u64 = 256 * 1024 * 1024;
    /// Largest AVB metadata block read into memory.
    pub const MAX_VBMETA: u64 = 1024 * 1024;
    /// Largest PIT read into memory.
    pub const MAX_PIT: u64 = 1024 * 1024;
    /// Files examined while scanning a folder.
    pub const MAX_SCAN_FILES: usize = 20_000;
    /// Folder depth followed while scanning.
    pub const MAX_SCAN_DEPTH: usize = 6;
    /// Block used for every streaming copy.
    pub const BLOCK: usize = 1024 * 1024;
}
