use std::fmt;

use rustodin_pit::PitError;

use crate::TransportError;

/// The reason code a device sends with a failure reply.
///
/// The meanings come from public documentation and are shown next to the raw
/// number, never instead of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceFailure(pub i32);

impl DeviceFailure {
    #[must_use]
    pub const fn meaning(self) -> Option<&'static str> {
        Some(match self.0 {
            -7 => "Ext4",
            -6 => "Size",
            -5 => "Auth",
            -4 => "Write",
            -3 => "Erase",
            -2 => "WP",
            _ => return None,
        })
    }
}

impl fmt::Display for DeviceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.meaning() {
            Some(meaning) => write!(f, "{} ({meaning})", self.0),
            None => write!(f, "{}", self.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    /// Devices take one session for each visit to Download Mode, and stay silent
    /// when it was used.
    #[error("the device did not answer the start of the session")]
    Silent,
    /// Only the length, because the reply may be a piece of the description of
    /// the device, which identifies one unit.
    #[error("unexpected handshake reply with {0} bytes")]
    Handshake(usize),
    /// Only the length, for the same reason.
    #[error("the device described itself with {0} bytes that make no sense")]
    Description(usize),
    #[error("the device answered {received:02x?} to command 0x{command:02x}")]
    UnexpectedReply { command: u32, received: Vec<u8> },
    #[error("the device refused command 0x{command:02x} with code {failure}")]
    Refused {
        command: u32,
        failure: DeviceFailure,
    },
    #[error("the device confirmed block {received} instead of {expected}")]
    PartMismatch { expected: u32, received: u32 },
    #[error("the device reported an invalid PIT size: {0} bytes")]
    PitSize(u32),
    #[error(transparent)]
    Pit(#[from] PitError),
    #[error("reading the image failed: {0}")]
    Source(String),
    #[error("the image is empty")]
    EmptyImage,
    #[error("version {0} of the protocol asks for an authentication that is not implemented")]
    Authentication(u32),
    #[error("writing to this device was not authorized")]
    WritesLocked,
}
