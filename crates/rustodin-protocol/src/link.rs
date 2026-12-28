//! What can be done before a session exists.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::{ProtocolError, Session, Transport, TransportKind, wire};

const HELLO_TIMEOUT: Duration = Duration::from_secs(1);

/// An open connection to a device in Download Mode.
#[derive(Debug)]
pub struct Link {
    transport: Box<dyn Transport>,
}

impl Link {
    #[must_use]
    pub fn new(transport: Box<dyn Transport>) -> Self {
        Self { transport }
    }

    #[must_use]
    pub fn kind(&self) -> TransportKind {
        self.transport.kind()
    }

    /// Asks the device to describe itself.
    ///
    /// The question only reads. Older bootloaders do not know it and stay
    /// silent, so it has to come before the handshake and the lack of an answer
    /// says nothing about the device.
    pub fn device_info(&mut self) -> Result<DownloadInfo, ProtocolError> {
        self.transport.write(wire::INFO, HELLO_TIMEOUT)?;
        let reply = self.transport.read(1024, HELLO_TIMEOUT)?;
        DownloadInfo::parse(&reply).ok_or(ProtocolError::UnexpectedReply {
            command: 0,
            received: reply,
        })
    }

    /// Performs the handshake and opens a session.
    ///
    /// A device accepts one handshake each time it enters Download Mode, so the
    /// session should be kept until the work is done.
    pub fn begin(mut self) -> Result<Session, ProtocolError> {
        self.transport.write(wire::HELLO, HELLO_TIMEOUT)?;
        let mut reply = without_description(self.transport.read(1024, HELLO_TIMEOUT)?);
        // The answer to the description query may arrive late, or end with an
        // empty packet, and then it is still waiting here.
        for _ in 0..2 {
            if reply.is_empty() {
                reply = without_description(self.transport.read(1024, HELLO_TIMEOUT)?);
            }
        }
        if reply != wire::HELLO_REPLY {
            return Err(ProtocolError::Handshake(reply));
        }
        Session::begin(self.transport)
    }
}

/// What follows the descriptions. A serial port may join answers in one read.
fn without_description(reply: Vec<u8>) -> Vec<u8> {
    let mut rest = reply.as_slice();
    loop {
        let zeros = rest.iter().take_while(|byte| **byte == 0).count();
        rest = &rest[zeros..];
        let Some(body) = rest.strip_prefix(b"@#") else {
            return rest.to_vec();
        };
        let end = body.windows(2).position(|pair| pair == b"@#");
        rest = end.map_or(&[], |end| &body[end + 2..]);
    }
}

/// Answer to the description query: `KEY=value;` pairs between `@#` and `@#`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadInfo {
    pub fields: BTreeMap<String, String>,
}

impl DownloadInfo {
    /// Fields that identify one physical unit.
    pub const PERSONAL: [&'static str; 2] = ["UN", "DID"];

    #[must_use]
    pub fn parse(raw: &[u8]) -> Option<Self> {
        let text = String::from_utf8_lossy(raw);
        let body = text.split("@#").nth(1)?;
        let fields: BTreeMap<String, String> = body
            .split(';')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (key.trim().to_owned(), printable(value)))
            .filter(|(key, value)| !key.is_empty() && !value.is_empty())
            .collect();
        (!fields.is_empty()).then_some(Self { fields })
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }
}

fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::TransportError;

    /// Gives the replies in order, whatever it is told.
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

    fn begin(replies: &[&[u8]]) -> Result<Session, ProtocolError> {
        let session = [0x64u32.to_le_bytes(), [0; 4]].concat();
        let replies = replies.iter().map(|r| r.to_vec()).chain([session]);
        Link::new(Box::new(Script(replies.collect()))).begin()
    }

    #[test]
    fn the_handshake_skips_what_is_left_of_the_description() {
        assert!(begin(&[b"LOKE"]).is_ok());
        assert!(begin(&[b"@#MODEL=SM-A015M;@#", b"", b"LOKE"]).is_ok());
        assert!(begin(&[b"@#MODEL=SM-A015M;@#\0\0LOKE"]).is_ok());
        assert!(begin(&[b"@#MODEL=A;@#\0\0@#MODEL=A;@#LOKE"]).is_ok());
        assert!(matches!(
            begin(&[b"NOPE", b"LOKE"]),
            Err(ProtocolError::Handshake(_))
        ));
    }

    #[test]
    fn reads_the_documented_form() {
        let raw =
            b"@#MODEL=SM-S918B;VENDOR=SAMSUNG;FWVER=;SALES=OXM;VER=S918BXXU3BWK5;DID=2B;@#\0\0";
        let info = DownloadInfo::parse(raw).unwrap();
        assert_eq!(info.get("MODEL"), Some("SM-S918B"));
        assert_eq!(info.get("SALES"), Some("OXM"));
        assert_eq!(info.get("FWVER"), None);
    }

    #[test]
    fn anything_else_is_refused() {
        for raw in [&b""[..], b"LOKE", b"@#", b"@#@#", &[0xFF; 40]] {
            assert_eq!(DownloadInfo::parse(raw), None);
        }
    }

    /// It has identifiers of the very unit, whole or in part.
    #[test]
    fn a_description_never_reaches_a_message() {
        for reply in [
            &b"\0\0@#MODEL=SM-A015M;UN=0123456789;@#"[..],
            b"456789;DID=0123;@#LOKE",
        ] {
            let error = begin(&[reply, b"", b""]).unwrap_err().to_string();
            assert!(!error.contains("34, 35"), "{error}");

            let mut events = Vec::new();
            let script = Box::new(Script([reply.to_vec()].into()));
            let read = crate::Traced::new(script, |event| events.push(event))
                .read(1024, HELLO_TIMEOUT)
                .unwrap();
            assert_eq!(read, reply, "the reply itself does not change");
            assert_eq!((events[0].len, events[0].head.len()), (reply.len(), 0));
        }
        let error = begin(&[b"NOPE"]).unwrap_err().to_string();
        assert!(error.contains("4e, 4f, 50, 45"), "{error}");
    }
}
