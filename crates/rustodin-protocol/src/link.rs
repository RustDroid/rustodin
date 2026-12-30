//! What can be done before a session exists.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::{ProtocolError, Session, Transport, TransportError, TransportKind, wire};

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
        DownloadInfo::parse(&reply).ok_or(ProtocolError::Description(reply.len()))
    }

    /// Performs the handshake and opens a session.
    ///
    /// A device accepts one handshake each time it enters Download Mode, so the
    /// session should be kept until the work is done.
    pub fn begin(mut self) -> Result<Session, ProtocolError> {
        self.transport
            .write(wire::HELLO, HELLO_TIMEOUT)
            .map_err(silent)?;
        let mut reply = self.hear()?;
        // The answer to the description query may arrive late, or end with an
        // empty packet, and then it is still waiting here.
        for _ in 0..2 {
            if reply.is_empty() {
                reply = self.hear()?;
            }
        }
        if reply != wire::HELLO_REPLY {
            return Err(ProtocolError::Handshake(reply.len()));
        }
        Session::begin(self.transport)
    }

    fn hear(&mut self) -> Result<Vec<u8>, ProtocolError> {
        self.transport
            .read(1024, HELLO_TIMEOUT)
            .map(without_description)
            .map_err(silent)
    }
}

fn silent(error: TransportError) -> ProtocolError {
    match error {
        TransportError::Timeout => ProtocolError::Silent,
        other => other.into(),
    }
}

/// What follows a description. A serial port may join two answers in one read.
fn without_description(reply: Vec<u8>) -> Vec<u8> {
    let Some(body) = reply.strip_prefix(b"@#") else {
        return reply;
    };
    let end = body.windows(2).position(|pair| pair == b"@#");
    let rest = end.map_or(&[][..], |end| &body[end + 2..]);
    rest.iter().copied().skip_while(|byte| *byte == 0).collect()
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
        assert!(matches!(
            begin(&[b"NOPE", b"LOKE"]),
            Err(ProtocolError::Handshake(_))
        ));
    }

    #[test]
    fn a_device_that_used_its_session_is_silent() {
        let cases: [&[&[u8]]; 3] = [&[], &[b""], &[b"@#MODEL=SM-G781B;@#"]];
        for replies in cases {
            let replies = replies.iter().map(|r| r.to_vec()).collect();
            let answer = Link::new(Box::new(Script(replies))).begin();
            assert_eq!(answer.unwrap_err(), ProtocolError::Silent);
        }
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
}
