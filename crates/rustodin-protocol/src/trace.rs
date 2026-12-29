//! Records the conversation for the technical log.
//!
//! Before the session a device may describe itself, with the numbers that
//! identify one unit. That answer can come late or in pieces, so nothing is
//! told about what arrives before the session except its length.

use std::fmt;
use std::time::Duration;

use crate::packet::REPLY_LEN;
use crate::{CONTROL_LEN, Transport, TransportError, TransportKind, wire};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Sent,
    Received,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEvent {
    pub direction: Direction,
    pub len: usize,
    /// The first bytes, enough to identify a command or a reply. `None` when
    /// they may identify the device.
    pub head: Option<Vec<u8>>,
}

/// Wraps a transport and reports control traffic. Image data is not reported.
pub struct Traced<F> {
    inner: Box<dyn Transport>,
    sink: F,
    /// The first command was sent, so what arrives now are replies to commands.
    in_session: bool,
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
        Self {
            inner,
            sink,
            in_session: false,
        }
    }

    fn report(&mut self, direction: Direction, data: &[u8]) {
        if data.len() > CONTROL_LEN {
            return;
        }
        let shown = match direction {
            Direction::Sent => {
                self.in_session |= data.len() == CONTROL_LEN;
                Some(32)
            }
            Direction::Received if self.in_session => Some(REPLY_LEN),
            Direction::Received => (data == wire::HELLO_REPLY).then_some(data.len()),
        };
        (self.sink)(TraceEvent {
            direction,
            len: data.len(),
            head: shown.map(|len| data[..data.len().min(len)].to_vec()),
        });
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

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::Link;

    #[derive(Debug)]
    struct Script(VecDeque<Vec<u8>>);

    impl Transport for Script {
        fn kind(&self) -> TransportKind {
            TransportKind::Simulated
        }
        fn write(&mut self, _: &[u8], _: Duration) -> Result<(), TransportError> {
            Ok(())
        }
        fn write_empty(&mut self, _: Duration) -> Result<(), TransportError> {
            Ok(())
        }
        fn read(&mut self, _: usize, _: Duration) -> Result<Vec<u8>, TransportError> {
            self.0.pop_front().ok_or(TransportError::Timeout)
        }
    }

    fn traced(replies: &[&[u8]]) -> (Link, Arc<Mutex<Vec<TraceEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let script = Script(replies.iter().map(|r| r.to_vec()).collect());
        let transport = Traced::new(Box::new(script), move |event| {
            sink.lock().unwrap().push(event);
        });
        (Link::new(Box::new(transport)), events)
    }

    fn received(events: &Mutex<Vec<TraceEvent>>) -> Vec<(usize, Option<Vec<u8>>)> {
        let events = events.lock().unwrap();
        let received = events.iter().filter(|e| e.direction == Direction::Received);
        received.map(|e| (e.len, e.head.clone())).collect()
    }

    const SESSION: [u8; 8] = [0x64, 0, 0, 0, 0, 0, 0, 0];

    #[test]
    fn the_description_of_the_device_is_not_reported() {
        let description = b"@#UN=CE0123456789;MODEL=SM-A015M;@#";
        let (mut link, events) = traced(&[description, b"LOKE", &SESSION]);
        assert_eq!(link.device_info().unwrap().get("MODEL"), Some("SM-A015M"));
        link.begin().unwrap();
        assert_eq!(
            received(&events),
            [
                (description.len(), None),
                (4, Some(b"LOKE".to_vec())),
                (8, Some(SESSION.to_vec())),
            ]
        );
    }

    #[test]
    fn neither_is_one_that_comes_late_or_in_pieces() {
        let cases: [&[&[u8]]; 4] = [
            &[b"@#UN=CE0123456789;@#", b"LOKE"],
            &[b"@#UN=CE0123456789;@#LOKE"],
            &[b"CE0123456789;@#"],
            &[b"6789;@#"],
        ];
        for replies in cases {
            let (link, events) = traced(replies);
            let error = link.begin().unwrap_err();
            let told = format!("{error} {error:?}");
            for unit in ["6789", "36, 37", "54, 55"] {
                assert!(!told.contains(unit), "{told}");
            }
            for (len, head) in received(&events) {
                assert_eq!(head, (len == 4).then(|| b"LOKE".to_vec()));
            }
        }
    }

    #[test]
    fn commands_are_reported() {
        let (link, events) = traced(&[b"LOKE", &SESSION]);
        link.begin().unwrap();
        let events = events.lock().unwrap();
        assert_eq!(events[0].head.as_deref(), Some(wire::HELLO));
        assert_eq!(events[2].len, CONTROL_LEN);
        assert_eq!(events[2].head.as_ref().map(Vec::len), Some(32));
    }
}
