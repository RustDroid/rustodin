//! Samsung Download Mode ("Odin") protocol.
//!
//! This is an independent implementation written from public documentation and
//! from observing how open source tools behave; `PROTOCOL.md` lists the
//! sources and marks what is confirmed, disputed or unknown.
//!
//! Commands that could damage a device or weaken its protections are not
//! implemented at all: repartitioning, PIT upload, NAND erase, flash-count
//! reset, region code change and security commands.

mod error;
mod link;
mod packet;
mod session;
mod trace;
mod transport;

pub use error::{DeviceFailure, ProtocolError};
pub use link::{DownloadInfo, Link};
pub use packet::CONTROL_LEN;
pub use session::{
    After, Capabilities, Destination, HardwareConsent, Session, Target, WriteAuthorization,
};
pub use trace::{Direction, TraceEvent, Traced};
pub use transport::{Transport, TransportError, TransportKind};

/// Values shared with the simulator, which plays the other side.
pub mod wire {
    pub const HELLO: &[u8] = b"ODIN";
    pub const HELLO_REPLY: &[u8] = b"LOKE";
    pub const INFO: &[u8] = b"DVIF";

    pub const SESSION: u32 = 0x64;
    pub const PIT: u32 = 0x65;
    pub const FILE: u32 = 0x66;
    pub const END: u32 = 0x67;
    pub const FAILURE: u32 = 0xFFFF_FFFF;
    /// Some bootloaders report failures with only the low byte set.
    pub const FAILURE_SHORT: u32 = 0xFF;

    pub const SESSION_BEGIN: u32 = 0x00;
    pub const SESSION_TOTAL_BYTES: u32 = 0x02;
    pub const SESSION_PART_SIZE: u32 = 0x05;

    pub const PIT_REQUEST: u32 = 0x01;
    pub const PIT_BLOCK: u32 = 0x02;
    pub const PIT_END: u32 = 0x03;
    pub const PIT_BLOCK_LEN: usize = 500;

    pub const FILE_REQUEST: u32 = 0x00;
    pub const FILE_SEQUENCE: u32 = 0x02;
    pub const FILE_SEQUENCE_END: u32 = 0x03;

    pub const END_SESSION: u32 = 0x00;
    pub const END_REBOOT: u32 = 0x01;
}
