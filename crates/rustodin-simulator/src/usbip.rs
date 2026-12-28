//! Plugs the simulated device into the USB bus of Linux. For tests only.
//!
//! The `vhci-hcd` module of the kernel attaches devices that live at the other
//! end of a socket, with the USB/IP protocol. For everything above it, the
//! device is on a cable: it is enumerated, gets a driver and a file in `/dev`,
//! and its transfers wait, fail and are cancelled like any other. That tests
//! the code that no simulator in memory can reach. It still says nothing about
//! real phones, because the answers are the ones of [`SimulatedDevice`].
//!
//! Needs root and `modprobe vhci-hcd`.

use std::collections::VecDeque;
use std::fs;
use std::io::{self, Error, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustodin_protocol::{Transport, TransportError};

use crate::{SimulatedDevice, SimulatedTransport};

/// Serial number of the device on the bus. Tests must check it before they open
/// anything, so that a real phone is never touched.
pub const SERIAL: &str = "RUSTODIN-EMULATED";
/// Name of the device on the bus.
pub const PRODUCT: &str = "Rustodin emulated device";

const CONTROLLER: &str = "/sys/devices/platform/vhci_hcd.0";
/// The first port for USB 2.0 devices.
const PORT: &str = "0";
const PATIENCE: Duration = Duration::from_secs(10);

const SUBMIT: u32 = 1;
const UNLINK: u32 = 2;
const SUBMIT_REPLY: u32 = 3;
const UNLINK_REPLY: u32 = 4;
/// `EPIPE`: the endpoint refuses the request.
const STALLED: i32 = -32;
/// `ECONNRESET`: the request was cancelled in time.
const CANCELLED: i32 = -104;

const DATA_OUT: u8 = 0x01;
const DATA_IN: u8 = 0x81;
const PACKET: usize = 512;

/// The device on the bus, until this is dropped.
#[derive(Debug)]
pub struct Plugged {
    server: Option<JoinHandle<()>>,
}

impl SimulatedDevice {
    /// Plugs the device into this computer. One at a time.
    pub fn plug(&self) -> io::Result<Plugged> {
        wait_for_port()?;
        let (ours, kernel) = UnixStream::pair()?;
        let device = self.clone();
        let server = thread::spawn(move || {
            let _ = serve(ours, &device);
        });
        // Port, socket, device number and speed, where 3 means 480 Mbit/s. The
        // kernel keeps its own reference to the socket.
        let request = format!("{PORT} {} 65538 3", kernel.as_raw_fd());
        fs::write(format!("{CONTROLLER}/attach"), request)?;
        Ok(Plugged {
            server: Some(server),
        })
    }
}

impl Drop for Plugged {
    fn drop(&mut self) {
        // It fails when the device already left on its own.
        let _ = fs::write(format!("{CONTROLLER}/detach"), PORT);
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
        let _ = wait_for_port();
    }
}

/// The kernel needs a moment to clean up after the last device.
fn wait_for_port() -> io::Result<()> {
    const FREE: &str = "004";
    let start = Instant::now();
    loop {
        let status = fs::read_to_string(format!("{CONTROLLER}/status"))?;
        let port = status.lines().nth(1).unwrap_or_default();
        if port.split_whitespace().nth(2) == Some(FREE) {
            return Ok(());
        }
        if start.elapsed() > PATIENCE {
            return Err(Error::other(format!("the port is still in use: {port}")));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Answers the kernel until the cable is pulled, by either side.
fn serve(mut socket: UnixStream, device: &SimulatedDevice) -> io::Result<()> {
    let mut data_pipe = DataPipe {
        transport: device.connect(),
        device: device.clone(),
        incoming: Vec::new(),
        waiting: VecDeque::new(),
    };
    // Requests that never get an answer, such as the ones for serial events.
    let mut ignored: Vec<u32> = Vec::new();
    loop {
        let mut head = [0u8; 48];
        socket.read_exact(&mut head)?;
        let word = |index: usize| {
            let at = index * 4;
            u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]])
        };
        let (command, sequence) = (word(0), word(1));
        match command {
            SUBMIT => {
                let (input, len) = (word(3) == 1, word(6) as usize);
                let mut data = vec![0; if input { 0 } else { len }];
                socket.read_exact(&mut data)?;
                let endpoint = word(4) as u8 | u8::from(input) << 7;
                match endpoint & 0x7F {
                    0 => {
                        let mut setup = [0; 8];
                        setup.copy_from_slice(&head[40..]);
                        match control(setup) {
                            Some(mut answer) if input => {
                                answer.truncate(len);
                                submitted(&mut socket, sequence, 0, answer.len(), &answer)?;
                            }
                            Some(_) => submitted(&mut socket, sequence, 0, len, &[])?,
                            None => submitted(&mut socket, sequence, STALLED, 0, &[])?,
                        }
                    }
                    _ if endpoint == DATA_OUT => {
                        // An error means that the scenario pulls the cable.
                        // Closing the socket does the same here.
                        data_pipe.receive(&data).map_err(Error::other)?;
                        submitted(&mut socket, sequence, 0, len, &[])?;
                    }
                    _ if endpoint == DATA_IN => data_pipe.waiting.push_back((sequence, len)),
                    _ => ignored.push(sequence),
                }
            }
            UNLINK => {
                let target = word(5);
                let pending = data_pipe.waiting.len() + ignored.len();
                data_pipe.waiting.retain(|(s, _)| *s != target);
                ignored.retain(|s| *s != target);
                let found = data_pipe.waiting.len() + ignored.len() < pending;
                let status = if found { CANCELLED } else { 0 };
                reply(&mut socket, UNLINK_REPLY, sequence, status, 0, &[])?;
            }
            other => return Err(Error::other(format!("unknown command {other}"))),
        }
        data_pipe.answer(&mut socket)?;
    }
}

/// The two bulk endpoints.
struct DataPipe {
    device: SimulatedDevice,
    transport: SimulatedTransport,
    /// Packets of a transfer that is not complete yet.
    incoming: Vec<u8>,
    /// Requests for data the device has not sent yet, with their sizes.
    waiting: VecDeque<(u32, usize)>,
}

impl DataPipe {
    /// The computer may split a transfer into requests of any size, as serial
    /// drivers do. Only a short packet or the expected size ends it.
    fn receive(&mut self, data: &[u8]) -> Result<(), TransportError> {
        if data.is_empty() && self.incoming.is_empty() {
            return self.transport.write_empty(PATIENCE);
        }
        self.incoming.extend_from_slice(data);
        let whole_packets = !data.is_empty() && data.len().is_multiple_of(PACKET);
        if whole_packets && self.incoming.len() < self.device.expected_len() {
            return Ok(());
        }
        let transfer = std::mem::take(&mut self.incoming);
        self.transport.write(&transfer, PATIENCE)
    }

    fn answer(&mut self, socket: &mut UnixStream) -> io::Result<()> {
        while let Some((sequence, len)) = self.waiting.front().copied() {
            let Ok(data) = self.transport.read(len, Duration::ZERO) else {
                break;
            };
            self.waiting.pop_front();
            submitted(socket, sequence, 0, data.len(), &data)?;
        }
        Ok(())
    }
}

fn submitted(
    socket: &mut UnixStream,
    sequence: u32,
    status: i32,
    len: usize,
    data: &[u8],
) -> io::Result<()> {
    reply(socket, SUBMIT_REPLY, sequence, status, len, data)
}

fn reply(
    socket: &mut UnixStream,
    command: u32,
    sequence: u32,
    status: i32,
    len: usize,
    data: &[u8],
) -> io::Result<()> {
    let words = [
        command,
        sequence,
        0,
        0,
        0,
        status.cast_unsigned(),
        u32::try_from(len).map_err(Error::other)?,
    ];
    let mut out: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    out.resize(48, 0);
    out.extend_from_slice(data);
    socket.write_all(&out)
}

/// The control endpoint. `None` refuses the request.
fn control(setup: [u8; 8]) -> Option<Vec<u8>> {
    const GET_STATUS: u8 = 0;
    const GET_DESCRIPTOR: u8 = 6;
    let [kind, request, index, table, ..] = setup;
    match (kind, request) {
        (0x80, GET_DESCRIPTOR) => descriptor(table, index),
        (0x80..=0x82, GET_STATUS) => Some(vec![0, 0]),
        // Choosing the configuration, and the settings of the serial line.
        _ if kind & 0x80 == 0 => Some(Vec::new()),
        _ => None,
    }
}

/// A serial device with one control and one data interface, which is the kind
/// of device `rustodin-usb` looks for.
#[rustfmt::skip]
fn descriptor(table: u8, index: u8) -> Option<Vec<u8>> {
    const DEVICE: [u8; 18] = [
        18, 1, 0x00, 0x02, 2, 0, 0, 64,
        0xE8, 0x04, 0x5D, 0x68, 0x00, 0x01, 1, 2, 3, 1,
    ];
    const CONFIGURATION: [u8; 67] = [
        9, 2, 67, 0, 2, 1, 0, 0xC0, 50,
        // Control interface, with the descriptors of a serial device.
        9, 4, 0, 0, 1, 2, 2, 1, 0,
        5, 0x24, 0, 0x10, 0x01,
        5, 0x24, 1, 0, 1,
        4, 0x24, 2, 2,
        5, 0x24, 6, 0, 1,
        7, 5, 0x82, 3, 16, 0, 9,
        // Data interface.
        9, 4, 1, 0, 2, 0x0A, 0, 0, 0,
        7, 5, DATA_IN, 2, 0x00, 0x02, 0,
        7, 5, DATA_OUT, 2, 0x00, 0x02, 0,
    ];
    match (table, index) {
        (1, 0) => Some(DEVICE.to_vec()),
        (2, 0) => Some(CONFIGURATION.to_vec()),
        (3, 0) => Some(vec![4, 3, 0x09, 0x04]),
        (3, 1) => Some(text("Rustodin")),
        (3, 2) => Some(text(PRODUCT)),
        (3, 3) => Some(text(SERIAL)),
        _ => None,
    }
}

fn text(value: &str) -> Vec<u8> {
    let mut out = vec![0, 3];
    out.extend(value.encode_utf16().flat_map(u16::to_le_bytes));
    out[0] = out.len() as u8;
    out
}
