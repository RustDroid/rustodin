//! Finds Samsung devices and opens the ones in Download Mode.

mod bulk;
mod detect;
#[cfg(all(test, target_os = "linux"))]
#[allow(clippy::unwrap_used, clippy::panic)]
mod emulated;
#[cfg(any(windows, all(test, target_os = "linux")))]
mod serial;
mod stability;

pub use detect::{Bus, DOWNLOAD_PRODUCTS, OtherPhone, SAMSUNG, UsbDevice, UsbMode, UsbSpeed, list};
pub use stability::Stability;

use rustodin_diagnostics::{Coded, ErrorCode};
use rustodin_protocol::Transport;

#[derive(Debug, thiserror::Error)]
pub enum UsbError {
    #[error("the device is no longer connected")]
    Gone,
    #[error("the device is not in Download Mode")]
    NotDownload,
    #[error("no interface with two bulk endpoints was found")]
    NoInterface,
    #[error("permission denied: {0}")]
    Permission(String),
    #[error("the device is in use: {0}")]
    Busy(String),
    #[error("no usable driver: {0}")]
    Driver(String),
    #[error("USB error: {0}")]
    Other(String),
}

impl Coded for UsbError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Gone => ErrorCode::UsbNotFound,
            Self::NotDownload => ErrorCode::DevMode,
            Self::NoInterface => ErrorCode::UsbInterface,
            Self::Permission(_) => ErrorCode::DrvPermission,
            Self::Busy(_) => ErrorCode::DrvBusy,
            Self::Driver(_) if cfg!(windows) => ErrorCode::DrvMissing,
            Self::Driver(_) => ErrorCode::DrvUnsupported,
            Self::Other(_) => ErrorCode::UsbTransfer,
        }
    }
}

impl From<nusb::Error> for UsbError {
    fn from(error: nusb::Error) -> Self {
        let text = error.to_string();
        match error.kind() {
            nusb::ErrorKind::Disconnected | nusb::ErrorKind::NotFound => Self::Gone,
            nusb::ErrorKind::Busy => Self::Busy(text),
            nusb::ErrorKind::PermissionDenied => Self::Permission(text),
            nusb::ErrorKind::Unsupported => Self::Driver(text),
            _ => Self::Other(text),
        }
    }
}

/// Opens a device in Download Mode. Nothing is sent to it yet.
pub fn open(device: &UsbDevice) -> Result<Box<dyn Transport>, UsbError> {
    if device.mode != UsbMode::Download {
        return Err(UsbError::NotDownload);
    }
    match bulk::BulkTransport::open(device) {
        Ok(transport) => Ok(Box::new(transport)),
        #[cfg(windows)]
        Err(UsbError::Driver(_) | UsbError::NoInterface | UsbError::Other(_)) => {
            Ok(Box::new(serial::SerialTransport::open(device)?))
        }
        Err(error) => Err(error),
    }
}
