use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use rustodin_core::{ConnectionMode, DeviceProfile, ModelNumber, catalog};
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
    #[error("the package could not be read: {0}")]
    Package(std::io::Error),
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
            Self::Package(_) => ErrorCode::IoRead,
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

/// One line of the list of devices.
///
/// The names are the ones a device gives when it connects, so they are there
/// even in modes in which it answers no questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: AdbState,
    /// `SM_G780G`. The server replaces the punctuation.
    pub model: Option<String>,
    /// `r8q`
    pub codename: Option<String>,
}

impl AdbDevice {
    #[must_use]
    pub fn new(serial: impl Into<String>, state: AdbState) -> Self {
        Self {
            serial: serial.into(),
            state,
            model: None,
            codename: None,
        }
    }

    /// Reads a line of `host:devices-l`, such as
    /// `R5CT1234XYZ  device usb:1-4 product:r8qxx model:SM_G780G device:r8q transport_id:2`.
    fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let serial = words.next()?;
        let state = AdbState::parse(words.next()?);
        let field = |name: &str| {
            line.split_whitespace()
                .find_map(|word| word.strip_prefix(name))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Some(Self {
            serial: serial.to_owned(),
            state,
            model: field("model:"),
            codename: field("device:"),
        })
    }

    /// The model number, if the device gives one of Samsung's.
    #[must_use]
    pub fn model_number(&self) -> Option<ModelNumber> {
        let model = self.model.as_deref()?.replacen('_', "-", 1);
        // Without the hyphen it could be the number of any other brand.
        (model.contains('-') || catalog::find(&model).is_some())
            .then(|| ModelNumber::parse(&model))
            .flatten()
    }

    /// Custom recoveries identify themselves on USB as Google, so there the
    /// names are the only way to recognize a Samsung.
    #[must_use]
    pub fn is_samsung(&self) -> bool {
        let known = |name: &String| catalog::by_codename(name).next().is_some();
        self.model_number().is_some()
            || (matches!(self.state, AdbState::Recovery | AdbState::Sideload)
                && self.codename.as_ref().is_some_and(known))
    }
}

/// Restarts offered by the ADB reboot service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RebootTarget {
    System,
    Recovery,
    Download,
    /// The recovery, already waiting for a package.
    Sideload,
}

impl RebootTarget {
    const fn argument(self) -> &'static str {
        match self {
            Self::System => "",
            Self::Recovery => "recovery",
            // Samsung's own name for this mode. `bootloader` also ends there.
            Self::Download => "download",
            Self::Sideload => "sideload",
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
            .query("host:devices-l")?
            .lines()
            .filter_map(AdbDevice::parse)
            .collect())
    }

    /// Runs one of the fixed commands of this crate. None of them writes.
    pub(crate) fn shell(&self, serial: &str, command: &str) -> Result<String, AdbError> {
        let stream = self.open(serial, &format!("shell:{command}"))?;
        let mut output = Vec::new();
        stream
            .take(MAX_OUTPUT)
            .read_to_end(&mut output)
            .map_err(|e| broken(&e))?;
        Ok(String::from_utf8_lossy(&output).into_owned())
    }

    /// Starts a service whose end is the device going away. Returns what it
    /// says until then, which is usually nothing.
    pub(crate) fn last_words(&self, serial: &str, service: &str) -> Result<String, AdbError> {
        let stream = self.open(serial, service)?;
        let mut output = Vec::new();
        // Leaving early could stop the command. Not hearing anything is fine.
        let _ = stream.take(MAX_OUTPUT).read_to_end(&mut output);
        Ok(String::from_utf8_lossy(&output).trim().to_owned())
    }

    /// Reads everything the Device Information tab shows.
    pub fn identify(&self, device: &AdbDevice) -> Result<DeviceProfile, AdbError> {
        match device.state {
            AdbState::Unauthorized => return Err(AdbError::Unauthorized),
            AdbState::Offline => return Err(AdbError::Offline),
            // Nothing can be asked in this mode.
            AdbState::Sideload => return Ok(identify::from_list(device)),
            _ => {}
        }
        let properties = match self.shell(&device.serial, "getprop") {
            Ok(text) => text,
            // The recovery of Samsung has no shell.
            Err(AdbError::Refused(_)) if device.state == AdbState::Recovery => {
                return Ok(identify::from_list(device));
            }
            Err(error) => return Err(error),
        };
        // Recovery images often lack these two. Their absence is not an error.
        let battery = self
            .shell(&device.serial, "dumpsys battery")
            .unwrap_or_default();
        let storage = self
            .shell(&device.serial, "df -k /data")
            .unwrap_or_default();
        let mut profile =
            identify::profile_from(device.state.mode(), &properties, &battery, &storage);
        for (fact, value) in identify::from_list(device).facts {
            profile.facts.entry(fact).or_insert(value);
        }
        Ok(profile)
    }

    pub fn reboot(&self, serial: &str, target: RebootTarget) -> Result<(), AdbError> {
        let answer = self.last_words(serial, &format!("reboot:{}", target.argument()))?;
        // The answer to a refused restart is a sentence. Until Android 9 only
        // a rooted system goes straight to the sideload.
        if answer.contains("root") || answer.contains("failed") {
            return Err(AdbError::Refused(answer));
        }
        Ok(())
    }

    /// Connects to a service of a device.
    pub(crate) fn open(&self, serial: &str, service: &str) -> Result<TcpStream, AdbError> {
        let mut stream = self.transport(serial)?;
        send(&mut stream, service)?;
        expect_okay(&mut stream)?;
        Ok(stream)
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

pub(crate) fn broken(error: &std::io::Error) -> AdbError {
    match error.kind() {
        ErrorKind::ConnectionRefused => AdbError::NoServer(error.to_string()),
        _ => AdbError::Protocol(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_devices_gives_the_names() {
        let line = "R5CT1234XYZ            sideload usb:1-4 product:r8qxx model:SM_G780G \
                    device:r8q transport_id:2";
        let device = AdbDevice::parse(line).unwrap();
        assert_eq!(device.serial, "R5CT1234XYZ");
        assert_eq!(device.state, AdbState::Sideload);
        assert_eq!(device.codename.as_deref(), Some("r8q"));
        assert_eq!(device.model_number().unwrap().as_str(), "SM-G780G");
        assert!(device.is_samsung());
        let bare = AdbDevice::parse("ABC\tunauthorized transport_id:1").unwrap();
        assert_eq!(bare, AdbDevice::new("ABC", AdbState::Unauthorized));
        assert_eq!(AdbDevice::parse(""), None);
    }

    #[test]
    fn other_brands_are_not_taken_for_a_samsung() {
        let device = |model: &str, codename: &str, state| AdbDevice {
            model: Some(model.into()),
            codename: Some(codename.into()),
            ..AdbDevice::new("X", state)
        };
        for (model, codename) in [
            ("Pixel_5", "redfin"),
            ("M2101K6G", "sweet"),
            ("sdk_gphone64_x86_64", "emu64xa"),
            ("LM_G710", "judyln"),
        ] {
            for state in [AdbState::Device, AdbState::Recovery] {
                assert!(!device(model, codename, state).is_samsung(), "{model}");
            }
        }
        // A custom recovery with a name of its own.
        assert!(device("twrp_r8q", "r8q", AdbState::Recovery).is_samsung());
        let fox = device("SAMSUNG_r8q", "r8q", AdbState::Sideload);
        assert!(fox.is_samsung() && fox.model_number().is_none());
        assert!(!device("twrp_r8q", "r8q", AdbState::Device).is_samsung());
    }
}
