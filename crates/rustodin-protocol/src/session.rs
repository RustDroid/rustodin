//! An open session: reading the PIT and sending images.

use std::io::Read;
use std::time::Duration;

use rustodin_pit::{BinaryType, Pit, PitEntry};

use crate::packet::{REPLY_LEN, Reply, control};
use crate::{ProtocolError, Transport, TransportKind, wire};

const SEND: Duration = Duration::from_secs(10);
const REPLY: Duration = Duration::from_secs(30);
/// Committing a sequence can involve erasing flash. Giving up early here would
/// abandon a write in progress, so the limit is generous.
const COMMIT: Duration = Duration::from_secs(120);
const EMPTY: Duration = Duration::from_millis(100);

/// What the device said when the session began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    pub raw: u32,
    /// Bytes per part.
    pub part_len: u32,
    /// Parts per sequence.
    pub sequence_parts: u32,
}

impl Capabilities {
    const LEGACY: (u32, u32) = (128 * 1024, 800);
    const NEGOTIATED: (u32, u32) = (1024 * 1024, 30);

    const fn new(raw: u32) -> Self {
        // Zero means the part size is fixed.
        let (part_len, sequence_parts) = if raw == 0 {
            Self::LEGACY
        } else {
            Self::NEGOTIATED
        };
        Self {
            raw,
            part_len,
            sequence_parts,
        }
    }

    #[must_use]
    pub const fn protocol_version(self) -> u32 {
        self.raw >> 16
    }

    /// From version 4 on, a public source says that the device wants an
    /// authentication before a flash, which this crate does not have.
    #[must_use]
    pub const fn needs_authentication(self) -> bool {
        self.protocol_version() >= 4
    }

    /// The device claims to accept LZ4 streams. Rustodin always decompresses on
    /// the computer, because that variant of the protocol is not well documented.
    #[must_use]
    pub const fn accepts_lz4(self) -> bool {
        self.raw & 0x8000 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Ap,
    Cp,
}

/// Where an image goes. It can only be built from a PIT entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub partition: String,
    destination: Destination,
    device_type: u32,
    id: u32,
}

impl Target {
    /// `None` when the entry has a kind of storage this tool does not know.
    #[must_use]
    pub fn from_entry(entry: &PitEntry) -> Option<Self> {
        let destination = match entry.binary_type {
            BinaryType::Ap => Destination::Ap,
            BinaryType::Cp => Destination::Cp,
            BinaryType::Other(_) => return None,
        };
        Some(Self {
            partition: entry.name.clone(),
            destination,
            device_type: entry.device_type,
            id: entry.id,
        })
    }
}

/// The conditions for writing to real hardware. All must hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareConsent {
    /// The user turned on the experimental setting for physical devices.
    pub experimental_enabled: bool,
    /// The compatibility analysis did not block this device and firmware.
    pub analysis_allows: bool,
    /// The user confirmed this very operation after reading the risks.
    pub user_confirmed: bool,
}

/// Permission to write, checked by the session before the first byte.
#[derive(Debug)]
pub struct WriteAuthorization {
    kind: TransportKind,
}

impl WriteAuthorization {
    /// Never valid for a real device.
    #[must_use]
    pub const fn simulated() -> Self {
        Self {
            kind: TransportKind::Simulated,
        }
    }

    #[must_use]
    pub const fn hardware(consent: HardwareConsent) -> Option<Self> {
        if consent.experimental_enabled && consent.analysis_allows && consent.user_confirmed {
            Some(Self {
                kind: TransportKind::Hardware,
            })
        } else {
            None
        }
    }
}

/// What to do when the session ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Reboot,
    /// The device stays in Download Mode but must re-enter it to be used again.
    Stay,
}

#[derive(Debug)]
pub struct Session {
    transport: Box<dyn Transport>,
    capabilities: Capabilities,
    writes_allowed: bool,
}

impl Session {
    pub(crate) fn begin(transport: Box<dyn Transport>) -> Result<Self, ProtocolError> {
        let mut session = Self {
            transport,
            capabilities: Capabilities::new(0),
            writes_allowed: false,
        };
        let raw = session.command(&[wire::SESSION, wire::SESSION_BEGIN, 0], REPLY)?;
        session.capabilities = Capabilities::new(raw);
        if raw != 0 {
            let part_len = session.capabilities.part_len;
            // Some devices take up to two minutes to answer this one.
            let status =
                session.command(&[wire::SESSION, wire::SESSION_PART_SIZE, part_len], COMMIT)?;
            if status != 0 {
                let mut received = wire::SESSION.to_le_bytes().to_vec();
                received.extend(status.to_le_bytes());
                return Err(ProtocolError::UnexpectedReply {
                    command: wire::SESSION,
                    received,
                });
            }
        }
        Ok(session)
    }

    #[must_use]
    pub const fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    #[must_use]
    pub fn kind(&self) -> TransportKind {
        self.transport.kind()
    }

    /// Reads the partition table. Returns the raw bytes too, so that they can
    /// be saved exactly as received.
    pub fn read_pit(&mut self) -> Result<(Pit, Vec<u8>), ProtocolError> {
        let size = self.command(&[wire::PIT, wire::PIT_REQUEST], REPLY)?;
        let len = usize::try_from(size).unwrap_or(usize::MAX);
        if len == 0 || len > rustodin_pit::MAX_LEN {
            return Err(ProtocolError::PitSize(size));
        }
        let mut data = Vec::with_capacity(len);
        let mut index = 0u32;
        while data.len() < len {
            let want = (len - data.len()).min(wire::PIT_BLOCK_LEN);
            self.send(&[wire::PIT, wire::PIT_BLOCK, index])?;
            let block = self.transport.read(want, REPLY)?;
            if block.len() != want {
                return Err(ProtocolError::UnexpectedReply {
                    command: wire::PIT,
                    received: block,
                });
            }
            data.extend(block);
            index += 1;
        }
        // The device closes the dump with an empty packet. Some omit it.
        let _ = self.transport.read(REPLY_LEN, EMPTY);
        self.command(&[wire::PIT, wire::PIT_END], REPLY)?;
        Ok((Pit::parse(&data)?, data))
    }

    /// Unlocks writing. The authorization must match the kind of transport, so
    /// one made for the simulator is useless against a real device.
    pub fn authorize(&mut self, authorization: &WriteAuthorization) -> Result<(), ProtocolError> {
        if authorization.kind != self.transport.kind() {
            return Err(ProtocolError::WritesLocked);
        }
        self.ensure_known()?;
        self.writes_allowed = true;
        Ok(())
    }

    /// Refuses a device whose way of flashing is not known.
    pub const fn ensure_known(&self) -> Result<(), ProtocolError> {
        if self.capabilities.needs_authentication() {
            return Err(ProtocolError::Authentication(
                self.capabilities.protocol_version(),
            ));
        }
        Ok(())
    }

    /// Announces how many bytes will follow, which the device uses for its own
    /// progress bar.
    pub fn announce_total(&mut self, bytes: u64) -> Result<(), ProtocolError> {
        self.ensure_writable()?;
        let (low, high) = (bytes as u32, (bytes >> 32) as u32);
        self.command(
            &[wire::SESSION, wire::SESSION_TOTAL_BYTES, low, high],
            REPLY,
        )?;
        Ok(())
    }

    /// Sends one image of exactly `len` bytes. `progress` receives the bytes
    /// the device confirmed so far.
    ///
    /// There is no cancellation and no retry. Stopping leaves a partition half
    /// written, and repeating a block that may have been accepted could write
    /// it twice; both decisions belong to the user.
    pub fn send_image(
        &mut self,
        target: &Target,
        image: &mut dyn Read,
        len: u64,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), ProtocolError> {
        self.ensure_writable()?;
        if len == 0 {
            return Err(ProtocolError::EmptyImage);
        }
        self.command(&[wire::FILE, wire::FILE_REQUEST], REPLY)?;

        let part_len = u64::from(self.capabilities.part_len);
        let sequence_len = part_len * u64::from(self.capabilities.sequence_parts);
        let mut part = vec![0u8; self.capabilities.part_len as usize];
        let mut sent = 0u64;
        while sent < len {
            let bytes = (len - sent).min(sequence_len);
            let parts = bytes.div_ceil(part_len);
            // Both values fit: a sequence is at most 100 MiB.
            let padded = (parts * part_len) as u32;
            self.command(&[wire::FILE, wire::FILE_SEQUENCE, padded], REPLY)?;
            for index in 0..parts as u32 {
                let want = (len - sent).min(part_len) as usize;
                image
                    .read_exact(&mut part[..want])
                    .map_err(|e| ProtocolError::Source(e.to_string()))?;
                part[want..].fill(0);
                if index > 0 {
                    // Required by some bootloaders and ignored by others.
                    let _ = self.transport.write_empty(EMPTY);
                }
                self.transport.write(&part, SEND)?;
                self.confirm_part(index)?;
                sent += want as u64;
                progress(sent);
            }
            self.finish_sequence(target, bytes as u32, sent == len)?;
        }
        Ok(())
    }

    fn confirm_part(&mut self, expected: u32) -> Result<(), ProtocolError> {
        let reply = Reply::parse(wire::FILE, &self.transport.read(REPLY_LEN, REPLY)?)?;
        // Known devices answer with either 0 or the command number here.
        if reply.kind != 0 {
            reply.expect(wire::FILE)?;
        }
        if reply.value != expected {
            return Err(ProtocolError::PartMismatch {
                expected,
                received: reply.value,
            });
        }
        Ok(())
    }

    fn finish_sequence(
        &mut self,
        target: &Target,
        bytes: u32,
        last: bool,
    ) -> Result<(), ProtocolError> {
        let last = u32::from(last);
        let fields = match target.destination {
            Destination::Ap => {
                vec![
                    wire::FILE,
                    wire::FILE_SEQUENCE_END,
                    0,
                    bytes,
                    0,
                    target.device_type,
                    target.id,
                    last,
                ]
            }
            Destination::Cp => {
                vec![
                    wire::FILE,
                    wire::FILE_SEQUENCE_END,
                    1,
                    bytes,
                    0,
                    target.device_type,
                    last,
                ]
            }
        };
        let _ = self.transport.write_empty(EMPTY);
        self.send(&fields)?;
        let _ = self.transport.write_empty(EMPTY);
        self.reply(wire::FILE, COMMIT)?;
        Ok(())
    }

    /// Ends the session.
    pub fn finish(mut self, after: After) -> Result<(), ProtocolError> {
        self.command(&[wire::END, wire::END_SESSION], REPLY)?;
        if after == After::Reboot {
            self.command(&[wire::END, wire::END_REBOOT], REPLY)?;
        }
        Ok(())
    }

    const fn ensure_writable(&self) -> Result<(), ProtocolError> {
        if self.writes_allowed {
            Ok(())
        } else {
            Err(ProtocolError::WritesLocked)
        }
    }

    fn send(&mut self, fields: &[u32]) -> Result<(), ProtocolError> {
        Ok(self.transport.write(&control(fields), SEND)?)
    }

    fn reply(&mut self, command: u32, timeout: Duration) -> Result<u32, ProtocolError> {
        Reply::parse(command, &self.transport.read(REPLY_LEN, timeout)?)?.expect(command)
    }

    fn command(&mut self, fields: &[u32], timeout: Duration) -> Result<u32, ProtocolError> {
        self.send(fields)?;
        self.reply(fields.first().copied().unwrap_or_default(), timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_needs_every_consent() {
        let full = HardwareConsent {
            experimental_enabled: true,
            analysis_allows: true,
            user_confirmed: true,
        };
        assert!(WriteAuthorization::hardware(full).is_some());
        for missing in [
            HardwareConsent {
                experimental_enabled: false,
                ..full
            },
            HardwareConsent {
                analysis_allows: false,
                ..full
            },
            HardwareConsent {
                user_confirmed: false,
                ..full
            },
        ] {
            assert!(
                WriteAuthorization::hardware(missing).is_none(),
                "{missing:?}"
            );
        }
    }

    #[test]
    fn capabilities_follow_the_first_reply() {
        let legacy = Capabilities::new(0);
        assert_eq!((legacy.part_len, legacy.sequence_parts), (131_072, 800));
        let modern = Capabilities::new(0x0003_8000);
        assert_eq!((modern.part_len, modern.sequence_parts), (1_048_576, 30));
        assert_eq!(modern.protocol_version(), 3);
        assert!(modern.accepts_lz4() && !legacy.accepts_lz4());
        assert!(!modern.needs_authentication() && !legacy.needs_authentication());
        assert!(Capabilities::new(0x0004_8000).needs_authentication());
    }
}
