//! Which code each technical error corresponds to.

use rustodin_core::InvalidTransition;
use rustodin_firmware::FirmwareError;
use rustodin_pit::PitError;
use rustodin_protocol::{ProtocolError, TransportError};

use crate::ErrorCode;

/// Implemented by every error a user can meet.
pub trait Coded {
    fn code(&self) -> ErrorCode;
}

impl Coded for PitError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::BadMagic(_) | Self::Empty => ErrorCode::PitMagic,
            Self::Truncated { .. } => ErrorCode::PitTruncated,
            Self::TooManyEntries(_) => ErrorCode::PitLimit,
        }
    }
}

impl Coded for FirmwareError {
    fn code(&self) -> ErrorCode {
        use std::io::ErrorKind;
        match self {
            Self::Io { source, .. } => match source.kind() {
                ErrorKind::StorageFull => ErrorCode::IoSpace,
                ErrorKind::ReadOnlyFilesystem | ErrorKind::AlreadyExists => ErrorCode::IoWrite,
                _ => ErrorCode::IoRead,
            },
            Self::Unrecognized(_) => ErrorCode::FwUnrecognized,
            Self::NotPackage(_) => ErrorCode::FwNotPackage,
            Self::Archive { .. } => ErrorCode::FwArchive,
            Self::UnsafeName(_) => ErrorCode::FwUnsafeName,
            Self::Limit(_) => ErrorCode::FwLimit,
            Self::Lz4 { .. } => ErrorCode::FwLz4,
            Self::Sparse { .. } => ErrorCode::FwSparse,
            Self::Short { .. } => ErrorCode::FwTruncated,
            Self::Pit(error) => error.code(),
            Self::Space { .. } => ErrorCode::IoSpace,
            Self::Encrypted => ErrorCode::FwEncrypted,
            Self::Changed(_) => ErrorCode::IoChanged,
            Self::Cancelled => ErrorCode::SysCancelled,
        }
    }
}

impl Coded for TransportError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Timeout => ErrorCode::UsbTimeout,
            Self::Disconnected => ErrorCode::UsbDisconnected,
            Self::Access(_) => ErrorCode::DrvPermission,
            Self::Io(_) => ErrorCode::UsbTransfer,
        }
    }
}

impl Coded for ProtocolError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Transport(error) => error.code(),
            Self::Silent | Self::Handshake(_) => ErrorCode::DevHandshake,
            Self::Description(_) | Self::UnexpectedReply { .. } => ErrorCode::DevReply,
            Self::Refused { failure, .. } => match failure.0 {
                -5 => ErrorCode::FlashAuth,
                -6 => ErrorCode::FlashSize,
                -4 | -3 => ErrorCode::FlashWrite,
                _ => ErrorCode::FlashRefused,
            },
            Self::PartMismatch { .. } => ErrorCode::FlashSequence,
            Self::PitSize(_) => ErrorCode::PitRead,
            Self::Pit(error) => error.code(),
            Self::Source(_) => ErrorCode::FlashSource,
            Self::EmptyImage => ErrorCode::FwEmpty,
            Self::Authentication(_) => ErrorCode::DevProtocol,
            Self::WritesLocked => ErrorCode::SecNotAuthorized,
        }
    }
}

impl Coded for InvalidTransition {
    fn code(&self) -> ErrorCode {
        ErrorCode::SysState
    }
}
