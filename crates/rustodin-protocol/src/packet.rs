//! Control packets and replies. Every integer is little-endian.

use crate::{DeviceFailure, ProtocolError, wire};

/// Every request is padded to this size.
pub const CONTROL_LEN: usize = 1024;
pub(crate) const REPLY_LEN: usize = 8;

/// Builds a request from its 32-bit fields.
pub(crate) fn control(fields: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CONTROL_LEN);
    for field in fields {
        out.extend(field.to_le_bytes());
    }
    out.resize(CONTROL_LEN, 0);
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reply {
    pub kind: u32,
    pub value: u32,
}

impl Reply {
    /// Decodes a reply to `command`, turning failures into errors.
    pub fn parse(command: u32, raw: &[u8]) -> Result<Self, ProtocolError> {
        let unexpected = || ProtocolError::UnexpectedReply {
            command,
            received: raw.to_vec(),
        };
        let field = |at: usize| -> Option<u32> {
            Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?))
        };
        if raw.len() != REPLY_LEN {
            return Err(unexpected());
        }
        let (kind, value) = (
            field(0).ok_or_else(unexpected)?,
            field(4).ok_or_else(unexpected)?,
        );
        if kind == wire::FAILURE || kind == wire::FAILURE_SHORT {
            let failure = DeviceFailure(value.cast_signed());
            return Err(ProtocolError::Refused { command, failure });
        }
        Ok(Self { kind, value })
    }

    /// Requires the reply to echo the command, as every group except file
    /// parts does.
    pub fn expect(self, command: u32) -> Result<u32, ProtocolError> {
        if self.kind == command {
            return Ok(self.value);
        }
        let mut received = self.kind.to_le_bytes().to_vec();
        received.extend(self.value.to_le_bytes());
        Err(ProtocolError::UnexpectedReply { command, received })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_packets_are_padded() {
        let packet = control(&[0x66, 0x02, 0x0010_0000]);
        assert_eq!(packet.len(), CONTROL_LEN);
        assert_eq!(&packet[..12], &[0x66, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0x10, 0]);
        assert!(packet[12..].iter().all(|b| *b == 0));
    }

    #[test]
    fn replies_are_checked() {
        let ok = Reply::parse(0x64, &[0x64, 0, 0, 0, 7, 0, 0, 0]).unwrap();
        assert_eq!(ok.expect(0x64), Ok(7));
        assert!(matches!(
            ok.expect(0x65),
            Err(ProtocolError::UnexpectedReply { .. })
        ));
        assert!(matches!(
            Reply::parse(0x64, &[0x64]),
            Err(ProtocolError::UnexpectedReply { .. })
        ));
        for kind in [[0xFF, 0, 0, 0], [0xFF; 4]] {
            let mut raw = kind.to_vec();
            raw.extend((-5i32).to_le_bytes());
            let error = Reply::parse(0x66, &raw).unwrap_err();
            assert_eq!(
                error,
                ProtocolError::Refused {
                    command: 0x66,
                    failure: DeviceFailure(-5)
                }
            );
            assert!(error.to_string().contains("-5 (Auth)"));
        }
    }
}
