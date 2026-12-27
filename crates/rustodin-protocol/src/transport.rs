use std::fmt;
use std::time::Duration;

/// Whether bytes reach a real device. The write gate depends on this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Hardware,
    Simulated,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    #[error("the device did not answer in time")]
    Timeout,
    #[error("the device was disconnected")]
    Disconnected,
    #[error("access to the device was denied: {0}")]
    Access(String),
    #[error("USB error: {0}")]
    Io(String),
}

/// A pair of bulk endpoints.
pub trait Transport: Send + fmt::Debug {
    fn kind(&self) -> TransportKind;

    /// Sends all of `data`.
    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), TransportError>;

    /// Sends a zero-length packet.
    fn write_empty(&mut self, timeout: Duration) -> Result<(), TransportError>;

    /// Receives one transfer of at most `max` bytes.
    fn read(&mut self, max: usize, timeout: Duration) -> Result<Vec<u8>, TransportError>;
}
