use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use rustodin_core::{ConnectionMode, DeviceProfile};
use rustodin_diagnostics::{Coded, ErrorCode};
use serde::Serialize;

use crate::identify;

#[derive(Debug, thiserror::Error)]
pub enum AdbError {
    #[error("the ADB server is not running: {0}")]
    NoServer(String),
    #[error("ADB error: {0}")]
    Refused(String),
    #[error("the device is waiting for authorization")]
    Unauthorized,
    #[error("the device is offline")]
    Offline,
    #[error("adb was not found on this computer")]
    NotInstalled,
    #[error("the download failed: {0}")]
    Download(String),
    #[error("the download was cancelled")]
    Cancelled,
    #[error("unexpected answer from the ADB server: {0}")]
    Protocol(String),
}

impl Coded for AdbError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::NoServer(_) => ErrorCode::AdbServer,
            Self::Refused(_) | Self::Protocol(_) => ErrorCode::AdbCommand,
            Self::Unauthorized => ErrorCode::AdbUnauthorized,
            Self::Offline => ErrorCode::AdbOffline,
            Self::NotInstalled => ErrorCode::AdbMissing,
            Self::Download(_) => ErrorCode::AdbDownload,
            Self::Cancelled => ErrorCode::SysCancelled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdbState {
    Device,
    Recovery,
    Sideload,
    Unauthorized,
    Offline,
    Other,
}

impl AdbState {
    fn parse(text: &str) -> Self {
        match text {
            "device" => Self::Device,
            "recovery" => Self::Recovery,
            "sideload" => Self::Sideload,
            "unauthorized" | "authorizing" => Self::Unauthorized,
            "offline" => Self::Offline,
            _ => Self::Other,
        }
    }

    #[must_use]
    pub const fn mode(self) -> ConnectionMode {
        match self {
            Self::Device => ConnectionMode::AndroidAdb,
            Self::Recovery => ConnectionMode::Recovery,
            Self::Sideload => ConnectionMode::Sideload,
            Self::Unauthorized => ConnectionMode::AdbUnauthorized,
            Self::Offline | Self::Other => ConnectionMode::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: AdbState,
}

/// Restarts offered by the ADB reboot service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RebootTarget {
    System,
    Recovery,
    Download,
}

impl RebootTarget {
    const fn argument(self) -> &'static str {
        match self {
            Self::System => "",
            Self::Recovery => "recovery",
            // Samsung's own name for this mode. `bootloader` also ends there.
            Self::Download => "download",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Client {
    address: SocketAddr,
}

impl Default for Client {
    fn default() -> Self {
        let port = std::env::var("ANDROID_ADB_SERVER_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(5037);
        Self::at(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
    }
}

const CONNECT: Duration = Duration::from_millis(500);
const ANSWER: Duration = Duration::from_secs(10);
/// `getprop` prints around 100 KB on a full Android system.
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;

impl Client {
    #[must_use]
    pub const fn at(address: SocketAddr) -> Self {
        Self { address }
    }

    pub fn version(&self) -> Result<u32, AdbError> {
        let text = self.query("host:version")?;
        u32::from_str_radix(&text, 16).map_err(|_| AdbError::Protocol(text))
    }

    pub fn devices(&self) -> Result<Vec<AdbDevice>, AdbError> {
        Ok(self
            .query("host:devices")?
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(serial, state)| AdbDevice {
                serial: serial.to_owned(),
                state: AdbState::parse(state.trim()),
            })
            .collect())
    }

    /// Runs one of the fixed, read-only commands used for identification.
    fn shell(&self, serial: &str, command: &str) -> Result<String, AdbError> {
        let mut stream = self.transport(serial)?;
        send(&mut stream, &format!("shell:{command}"))?;
        expect_okay(&mut stream)?;
        let mut output = Vec::new();
        stream
            .take(MAX_OUTPUT)
            .read_to_end(&mut output)
            .map_err(|e| broken(&e))?;
        Ok(String::from_utf8_lossy(&output).into_owned())
    }

    /// Reads everything the Device Information tab shows.
    pub fn identify(&self, device: &AdbDevice) -> Result<DeviceProfile, AdbError> {
        match device.state {
            AdbState::Unauthorized => return Err(AdbError::Unauthorized),
            AdbState::Offline => return Err(AdbError::Offline),
            _ => {}
        }
        let properties = self.shell(&device.serial, "getprop")?;
        // Recovery images often lack these two. Their absence is not an error.
        let battery = self
            .shell(&device.serial, "dumpsys battery")
            .unwrap_or_default();
        let storage = self
            .shell(&device.serial, "df -k /data")
            .unwrap_or_default();
        Ok(identify::profile_from(
            device.state.mode(),
            &properties,
            &battery,
            &storage,
        ))
    }

    pub fn reboot(&self, serial: &str, target: RebootTarget) -> Result<(), AdbError> {
        let mut stream = self.transport(serial)?;
        send(&mut stream, &format!("reboot:{}", target.argument()))?;
        expect_okay(&mut stream)
    }

    fn transport(&self, serial: &str) -> Result<TcpStream, AdbError> {
        let mut stream = self.connect()?;
        send(&mut stream, &format!("host:transport:{serial}"))?;
        expect_okay(&mut stream)?;
        Ok(stream)
    }

    fn query(&self, request: &str) -> Result<String, AdbError> {
        let mut stream = self.connect()?;
        send(&mut stream, request)?;
        expect_okay(&mut stream)?;
        read_text(&mut stream)
    }

    fn connect(&self) -> Result<TcpStream, AdbError> {
        let stream = TcpStream::connect_timeout(&self.address, CONNECT)
            .map_err(|e| AdbError::NoServer(e.to_string()))?;
        stream
            .set_read_timeout(Some(ANSWER))
            .map_err(|e| broken(&e))?;
        stream
            .set_write_timeout(Some(ANSWER))
            .map_err(|e| broken(&e))?;
        Ok(stream)
    }
}

/// Requests are prefixed with their length as four hexadecimal digits.
fn send(stream: &mut TcpStream, request: &str) -> Result<(), AdbError> {
    let message = format!("{:04x}{request}", request.len());
    stream.write_all(message.as_bytes()).map_err(|e| broken(&e))
}

fn expect_okay(stream: &mut TcpStream) -> Result<(), AdbError> {
    let mut status = [0u8; 4];
    stream.read_exact(&mut status).map_err(|e| broken(&e))?;
    match &status {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let reason = read_text(stream)?;
            Err(if reason.contains("unauthorized") {
                AdbError::Unauthorized
            } else if reason.contains("offline") {
                AdbError::Offline
            } else {
                AdbError::Refused(reason)
            })
        }
        other => Err(AdbError::Protocol(
            String::from_utf8_lossy(other).into_owned(),
        )),
    }
}

fn read_text(stream: &mut TcpStream) -> Result<String, AdbError> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).map_err(|e| broken(&e))?;
    let len = std::str::from_utf8(&len)
        .ok()
        .and_then(|digits| usize::from_str_radix(digits, 16).ok())
        .ok_or_else(|| AdbError::Protocol(String::from_utf8_lossy(&len).into_owned()))?;
    let mut text = vec![0u8; len];
    stream.read_exact(&mut text).map_err(|e| broken(&e))?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn broken(error: &std::io::Error) -> AdbError {
    match error.kind() {
        ErrorKind::ConnectionRefused => AdbError::NoServer(error.to_string()),
        _ => AdbError::Protocol(error.to_string()),
    }
}
