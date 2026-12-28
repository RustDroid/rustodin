//! Records the conversation for the technical log.

use std::fmt;
use std::time::Duration;

use crate::error::SHOWN_REPLY;
use crate::{CONTROL_LEN, Transport, TransportError, TransportKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Sent,
    Received,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEvent {
    pub direction: Direction,
    pub len: usize,
    /// The first bytes, enough to identify a command. Empty for a long reply.
    pub head: Vec<u8>,
}

/// Wraps a transport and reports control traffic. Image data is not reported.
pub struct Traced<F> {
    inner: Box<dyn Transport>,
    sink: F,
}

impl<F> fmt::Debug for Traced<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traced")
            .field("inner", &self.inner)
            .finish_non_exhaustive()
    }
}

impl<F: FnMut(TraceEvent) + Send> Traced<F> {
    pub fn new(inner: Box<dyn Transport>, sink: F) -> Self {
        Self { inner, sink }
    }

    fn report(&mut self, direction: Direction, data: &[u8]) {
        if data.len() <= CONTROL_LEN {
            let head = match direction {
                Direction::Received if data.len() > SHOWN_REPLY => Vec::new(),
                _ => data[..data.len().min(32)].to_vec(),
            };
            (self.sink)(TraceEvent {
                direction,
                len: data.len(),
                head,
            });
        }
    }
}

impl<F: FnMut(TraceEvent) + Send> Transport for Traced<F> {
    fn kind(&self) -> TransportKind {
        self.inner.kind()
    }

    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), TransportError> {
        self.report(Direction::Sent, data);
        self.inner.write(data, timeout)
    }

    fn write_empty(&mut self, timeout: Duration) -> Result<(), TransportError> {
        self.inner.write_empty(timeout)
    }

    fn read(&mut self, max: usize, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let data = self.inner.read(max, timeout)?;
        self.report(Direction::Received, &data);
        Ok(data)
    }
}
