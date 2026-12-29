//! The device side of the protocol.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rustodin_pit::{BinaryType, Pit};
use rustodin_protocol::{CONTROL_LEN, Transport, TransportError, TransportKind, wire};

use crate::{MODEL, Scenario, UNIT, VERSION, partition_table};

/// What a partition received.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    pub len: u64,
    /// True once the host marked the last sequence.
    pub complete: bool,
    /// The data itself, kept only when requested.
    pub data: Vec<u8>,
}

/// A device that can be plugged into any number of transports, like a phone
/// that is unplugged and plugged in again.
#[derive(Debug, Clone)]
pub struct SimulatedDevice {
    state: Arc<Mutex<State>>,
}

#[derive(Debug)]
struct State {
    scenario: Scenario,
    pit: Pit,
    pit_bytes: Vec<u8>,
    capabilities: u32,
    keep_data: bool,
    bytes_per_second: Option<u64>,
    fail_after: u64,

    phase: Phase,
    part_len: usize,
    outbox: VecDeque<Vec<u8>>,
    image_bytes: u64,
    announced: Option<u64>,
    written: BTreeMap<String, Written>,
    pending: Vec<u8>,
    /// Whether the image that is arriving is a boot image in which no signer
    /// block was seen. `None` before its first block.
    unsigned: Option<bool>,
    violations: Vec<String>,
    connected: bool,
    silent: bool,
    rebooted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Waiting for the handshake.
    Idle,
    Greeted,
    Open,
    /// An image was announced; `target` is unknown until the sequence ends.
    File,
    Sequence {
        parts: u32,
        received: u32,
    },
    SequenceDone {
        bytes: u64,
    },
    /// The session ended; only a reboot request is still accepted.
    Ended,
    Closed,
}

impl SimulatedDevice {
    #[must_use]
    pub fn new(scenario: Scenario) -> Self {
        let pit = partition_table();
        let mut pit_bytes = pit.to_bytes();
        // Real devices send a fixed-size block.
        pit_bytes.resize(16 * 1024, 0);
        Self {
            state: Arc::new(Mutex::new(State {
                scenario,
                pit,
                pit_bytes,
                capabilities: 0x0003_0000,
                keep_data: false,
                bytes_per_second: None,
                fail_after: 3 * 1024 * 1024,
                phase: Phase::Idle,
                part_len: 128 * 1024,
                outbox: VecDeque::new(),
                image_bytes: 0,
                announced: None,
                written: BTreeMap::new(),
                pending: Vec::new(),
                unsigned: None,
                violations: Vec::new(),
                connected: true,
                silent: false,
                rebooted: false,
            })),
        }
    }

    /// Answers the session request with zero, as old devices do.
    #[must_use]
    pub fn legacy(self) -> Self {
        self.lock().capabilities = 0;
        self
    }

    /// Reports the version of the protocol that wants an authentication.
    #[must_use]
    pub fn authenticated(self) -> Self {
        self.lock().capabilities = 0x0004_8000;
        self
    }

    /// Keeps everything received, for comparison in tests.
    #[must_use]
    pub fn keep_data(self) -> Self {
        self.lock().keep_data = true;
        self
    }

    /// Limits the transfer rate, so that progress can be watched.
    #[must_use]
    pub fn paced(self, bytes_per_second: u64) -> Self {
        self.lock().bytes_per_second = Some(bytes_per_second.max(1));
        self
    }

    /// Image bytes accepted before a failing scenario fails.
    #[must_use]
    pub fn fail_after(self, bytes: u64) -> Self {
        self.lock().fail_after = bytes;
        self
    }

    /// Leaves Download Mode and enters it again, which clears every failure.
    pub fn restart(&self) {
        let mut state = self.lock();
        state.phase = Phase::Idle;
        state.outbox.clear();
        state.pending.clear();
        state.unsigned = None;
        state.part_len = 128 * 1024;
        state.image_bytes = 0;
        state.connected = true;
        state.silent = false;
    }

    /// Plugs the cable in.
    #[must_use]
    pub fn connect(&self) -> SimulatedTransport {
        SimulatedTransport {
            device: self.clone(),
        }
    }

    #[must_use]
    pub fn written(&self) -> BTreeMap<String, Written> {
        self.lock().written.clone()
    }

    /// Everything the host did out of order. Empty for a correct host.
    #[must_use]
    pub fn violations(&self) -> Vec<String> {
        self.lock().violations.clone()
    }

    /// Size of the next transfer from the host, which tells where one ends when
    /// it arrives in pieces.
    #[must_use]
    pub fn expected_len(&self) -> usize {
        let state = self.lock();
        match state.phase {
            Phase::Sequence { .. } => state.part_len,
            _ => CONTROL_LEN,
        }
    }

    #[must_use]
    pub fn announced_total(&self) -> Option<u64> {
        self.lock().announced
    }

    #[must_use]
    pub fn image_bytes(&self) -> u64 {
        self.lock().image_bytes
    }

    #[must_use]
    pub fn rebooted(&self) -> bool {
        self.lock().rebooted
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.lock().connected
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug)]
pub struct SimulatedTransport {
    device: SimulatedDevice,
}

impl Transport for SimulatedTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::Simulated
    }

    fn write(&mut self, data: &[u8], _timeout: Duration) -> Result<(), TransportError> {
        let delay = {
            let mut state = self.device.lock();
            if !state.connected {
                return Err(TransportError::Disconnected);
            }
            if !state.silent {
                state.receive(data);
            }
            if !state.connected {
                return Err(TransportError::Disconnected);
            }
            state
                .bytes_per_second
                .filter(|_| data.len() > CONTROL_LEN)
                .map(|rate| Duration::from_secs_f64(data.len() as f64 / rate as f64))
        };
        if let Some(delay) = delay {
            thread::sleep(delay);
        }
        Ok(())
    }

    fn write_empty(&mut self, _timeout: Duration) -> Result<(), TransportError> {
        if self.device.lock().connected {
            Ok(())
        } else {
            Err(TransportError::Disconnected)
        }
    }

    /// Never waits: a missing answer is reported at once as a timeout.
    fn read(&mut self, max: usize, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let mut state = self.device.lock();
        if !state.connected {
            return Err(TransportError::Disconnected);
        }
        let mut reply = state.outbox.pop_front().ok_or(TransportError::Timeout)?;
        reply.truncate(max);
        Ok(reply)
    }
}

impl State {
    fn receive(&mut self, data: &[u8]) {
        if let Phase::Sequence { parts, received } = self.phase {
            self.receive_part(data, parts, received);
            return;
        }
        match (self.phase, data) {
            (Phase::Idle, wire::HELLO) => {
                self.phase = Phase::Greeted;
                self.outbox.push_back(wire::HELLO_REPLY.to_vec());
            }
            (Phase::Idle, wire::INFO) => {
                let text = format!(
                    "@#MODEL={MODEL};UN={UNIT};VENDOR=RUSTODIN;SALES=SIM;VER={VERSION};DID=00;@#"
                );
                self.outbox.push_back(text.into_bytes());
            }
            (Phase::Idle | Phase::Ended | Phase::Closed, _)
                if self.phase != Phase::Ended || data.len() != CONTROL_LEN =>
            {
                // A real device ignores what it does not understand here.
                self.violations
                    .push(format!("{} bytes outside a session", data.len()));
            }
            _ if data.len() == CONTROL_LEN => self.command(data),
            _ => self.refuse(0, "packet of the wrong size"),
        }
    }

    fn command(&mut self, data: &[u8]) {
        let field = |index: usize| {
            let at = index * 4;
            u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
        };
        let (group, request) = (field(0), field(1));
        match (group, request, self.phase) {
            (wire::SESSION, wire::SESSION_BEGIN, Phase::Greeted) => {
                self.phase = Phase::Open;
                self.reply(group, self.capabilities);
            }
            (wire::SESSION, wire::SESSION_PART_SIZE, Phase::Open) if self.capabilities != 0 => {
                self.part_len = field(2) as usize;
                self.reply(group, 0);
            }
            (wire::SESSION, wire::SESSION_TOTAL_BYTES, Phase::Open) => {
                self.announced = Some(u64::from(field(2)) | u64::from(field(3)) << 32);
                self.reply(group, 0);
            }
            (wire::PIT, wire::PIT_REQUEST, Phase::Open) => {
                self.reply(group, self.pit_bytes.len() as u32);
            }
            (wire::PIT, wire::PIT_BLOCK, Phase::Open) => self.send_pit_block(field(2) as usize),
            (wire::PIT, wire::PIT_END, Phase::Open) => self.reply(group, 0),
            (wire::FILE, wire::FILE_REQUEST, Phase::Open) => {
                self.phase = Phase::File;
                self.reply(group, 0);
            }
            (wire::FILE, wire::FILE_SEQUENCE, Phase::File) => {
                let len = field(2) as usize;
                if len == 0 || !len.is_multiple_of(self.part_len) {
                    self.refuse(group, "sequence size is not a multiple of the part size");
                    return;
                }
                self.phase = Phase::Sequence {
                    parts: (len / self.part_len) as u32,
                    received: 0,
                };
                self.reply(group, 0);
            }
            (wire::FILE, wire::FILE_SEQUENCE_END, Phase::SequenceDone { bytes }) => {
                self.finish_sequence(group, bytes, [field(2), field(3), field(6), field(7)]);
            }
            (wire::END, wire::END_SESSION, Phase::Open) => {
                self.phase = Phase::Ended;
                self.reply(group, 0);
            }
            (wire::END, wire::END_REBOOT, Phase::Ended) => {
                self.phase = Phase::Closed;
                self.rebooted = true;
                self.reply(group, 0);
            }
            _ => self.refuse(
                group,
                &format!("command {group:#x}/{request:#x} during {:?}", self.phase),
            ),
        }
    }

    fn send_pit_block(&mut self, index: usize) {
        let start = index.saturating_mul(wire::PIT_BLOCK_LEN);
        let end = (start + wire::PIT_BLOCK_LEN).min(self.pit_bytes.len());
        let Some(block) = self.pit_bytes.get(start..end).filter(|b| !b.is_empty()) else {
            self.refuse(wire::PIT, "PIT block out of range");
            return;
        };
        self.outbox.push_back(block.to_vec());
        if end == self.pit_bytes.len() {
            self.outbox.push_back(Vec::new());
        }
    }

    fn receive_part(&mut self, data: &[u8], parts: u32, received: u32) {
        if data.len() != self.part_len {
            self.refuse(wire::FILE, "image block of the wrong size");
            return;
        }
        self.image_bytes += data.len() as u64;
        if self.keep_data {
            self.pending.extend_from_slice(data);
        }
        let unsigned = self
            .unsigned
            .unwrap_or_else(|| data.starts_with(b"ANDROID!"));
        self.unsigned = Some(unsigned && !data.windows(11).any(|w| w == b"SignerVer02"));
        let failing = self.image_bytes > self.fail_after;
        match self.scenario {
            Scenario::Disconnect if failing => {
                self.connected = false;
                return;
            }
            Scenario::Timeout if failing => {
                self.silent = true;
                return;
            }
            Scenario::TransferError if failing => {
                self.fail(-4);
                return;
            }
            _ => {}
        }
        self.outbox.push_back(reply_bytes(0, received));
        let received = received + 1;
        self.phase = if received == parts {
            Phase::SequenceDone {
                bytes: u64::from(parts) * self.part_len as u64,
            }
        } else {
            Phase::Sequence { parts, received }
        };
    }

    /// `fields` holds destination, byte count and the two words whose meaning
    /// depends on the destination.
    fn finish_sequence(&mut self, group: u32, received: u64, fields: [u32; 4]) {
        let [destination, bytes, a, b] = fields;
        let bytes = u64::from(bytes);
        let (partition, last) = match destination {
            0 => (
                self.pit
                    .entries
                    .iter()
                    .find(|e| e.id == a && e.binary_type == BinaryType::Ap),
                b,
            ),
            1 => (
                self.pit
                    .entries
                    .iter()
                    .find(|e| e.binary_type == BinaryType::Cp),
                a,
            ),
            _ => (None, 0),
        };
        let Some(name) = partition.map(|e| e.name.clone()) else {
            self.refuse(group, "unknown partition");
            return;
        };
        if bytes == 0 || bytes > received || received - bytes >= self.part_len as u64 {
            self.refuse(group, "byte count does not match the blocks received");
            return;
        }
        if self.scenario == Scenario::VerificationFailure
            && last == 1
            && self.image_bytes > self.fail_after
        {
            self.fail(-5);
            return;
        }
        let unsigned = last == 1 && self.unsigned.take() == Some(true);
        if unsigned && self.scenario != Scenario::UnlockedBootloader {
            // A locked bootloader refuses what Samsung did not sign.
            self.fail(-5);
            return;
        }
        let entry = self.written.entry(name).or_default();
        if entry.complete {
            // The host sent the same partition twice.
            *entry = Written::default();
        }
        entry.len += bytes;
        entry.complete = last == 1;
        self.pending.truncate(bytes as usize);
        entry.data.append(&mut self.pending);
        self.phase = if last == 1 { Phase::Open } else { Phase::File };
        self.reply(group, 0);
    }

    fn reply(&mut self, kind: u32, value: u32) {
        self.outbox.push_back(reply_bytes(kind, value));
    }

    fn fail(&mut self, code: i32) {
        self.phase = Phase::Closed;
        self.outbox
            .push_back(reply_bytes(wire::FAILURE, code.cast_unsigned()));
    }

    fn refuse(&mut self, group: u32, reason: &str) {
        self.violations.push(format!("{group:#x}: {reason}"));
        self.fail(-1);
    }
}

fn reply_bytes(kind: u32, value: u32) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend(value.to_le_bytes());
    out
}
