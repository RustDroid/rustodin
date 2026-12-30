//! ADB sideload: the recovery installs a package that stays on this computer.
//!
//! The protocol is the one of the `adb` program and of `minadbd`, on the other
//! side: the computer announces the size of the file and of a block, the device
//! asks for blocks by number, in any order and as often as it likes, and says
//! `DONEDONE` at the end.

use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::client::broken;
use crate::{AdbError, Client};

const BLOCK: u64 = 64 * 1024;
/// How often a silent device is checked on, while it writes.
const TICK: Duration = Duration::from_millis(250);
/// A device that stops taking data for this long is not coming back.
const STUCK: Duration = Duration::from_secs(120);

/// How a sideload ended, as far as the computer can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideloadEnd {
    /// The recovery is done. It says the same after a failed installation.
    Finished,
    /// The recovery says that it failed.
    Failed,
    /// The connection ended without a last word, which some recoveries do even
    /// after a success.
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sideloaded {
    pub end: SideloadEnd,
    /// Bytes sent. A recovery that verifies the package reads it twice.
    pub sent: u64,
}

/// A log file of the recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLog {
    /// `recovery.log`
    pub name: &'static str,
    pub text: String,
}

/// The files where AOSP and TWRP keep the log of an installation.
const LOGS: [(&str, &str); 4] = [
    ("recovery.log", "/tmp/recovery.log"),
    ("last_log.txt", "/cache/recovery/last_log"),
    ("last_install.txt", "/cache/recovery/last_install"),
    ("last_log_data.txt", "/data/cache/recovery/last_log"),
];

impl Client {
    /// Opens the sideload of TWRP and of the recoveries made from it, with
    /// their own [documented command](https://twrp.me/faq/openrecoveryscript.html).
    /// Returns false on any other recovery, without doing anything.
    ///
    /// `OrangeFox` has the command and not the property of TWRP.
    pub fn open_twrp_sideload(&self, serial: &str) -> Result<bool, AdbError> {
        let found = self.shell(serial, "getprop ro.twrp.version; command -v twrp")?;
        if found.trim().is_empty() {
            return Ok(false);
        }
        self.last_words(serial, "shell:twrp sideload")?;
        Ok(true)
    }

    /// Serves `package` until the recovery is done with it.
    ///
    /// `tick` receives the bytes sent so far, several times a second. There is
    /// no way to stop: the recovery may be writing at any moment.
    pub fn sideload(
        &self,
        serial: &str,
        package: &mut (impl Read + Seek),
        len: u64,
        tick: &mut dyn FnMut(u64),
    ) -> Result<Sideloaded, AdbError> {
        let mut stream = self.open(serial, &format!("sideload-host:{len}:{BLOCK}"))?;
        stream
            .set_read_timeout(Some(TICK))
            .and_then(|()| stream.set_write_timeout(Some(STUCK)))
            .map_err(|e| broken(&e))?;
        let mut sent = 0u64;
        let mut buffer = Vec::new();
        loop {
            tick(sent);
            let end = match request(&mut stream, &mut || tick(sent))? {
                None => SideloadEnd::Closed,
                Some(word) if &word == b"DONEDONE" => SideloadEnd::Finished,
                Some(word) if &word == b"FAILFAIL" => SideloadEnd::Failed,
                Some(word) => {
                    let block = number(&word)?;
                    let start = block
                        .checked_mul(BLOCK)
                        .filter(|start| *start < len)
                        .ok_or_else(|| {
                            AdbError::Protocol(format!("block {block} is past the end"))
                        })?;
                    let size = BLOCK.min(len - start);
                    buffer.resize(size as usize, 0);
                    package
                        .seek(SeekFrom::Start(start))
                        .and_then(|_| package.read_exact(&mut buffer))
                        .map_err(AdbError::Package)?;
                    match stream.write_all(&buffer) {
                        Ok(()) => {
                            sent += size;
                            continue;
                        }
                        Err(error) if gone(error.kind()) => SideloadEnd::Closed,
                        Err(error) => return Err(broken(&error)),
                    }
                }
            };
            return Ok(Sideloaded { end, sent });
        }
    }

    /// Copies the logs of the recovery. Empty if it has a shell but no logs.
    ///
    /// The recovery of Samsung has no shell and refuses.
    pub fn install_logs(&self, serial: &str) -> Result<Vec<InstallLog>, AdbError> {
        let mut logs = Vec::new();
        for (name, path) in LOGS {
            let text = self.shell(serial, &format!("cat {path} 2>/dev/null"))?;
            let text = text.replace("\r\n", "\n");
            if !text.trim().is_empty() {
                logs.push(InstallLog { name, text });
            }
        }
        Ok(logs)
    }
}

/// Eight characters, or `None` if the connection ends before them.
fn request(stream: &mut TcpStream, waiting: &mut dyn FnMut()) -> Result<Option<[u8; 8]>, AdbError> {
    let mut word = [0u8; 8];
    let mut have = 0;
    while have < word.len() {
        match stream.read(&mut word[have..]) {
            Ok(0) => return Ok(None),
            Ok(read) => have += read,
            Err(error) => match error.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut => waiting(),
                ErrorKind::Interrupted => {}
                kind if gone(kind) => return Ok(None),
                _ => return Err(broken(&error)),
            },
        }
    }
    Ok(Some(word))
}

fn gone(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe
    )
}

fn number(word: &[u8; 8]) -> Result<u64, AdbError> {
    std::str::from_utf8(word)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .ok_or_else(|| AdbError::Protocol(String::from_utf8_lossy(word).into_owned()))
}

/// What the log of a recovery says about the last installation in it.
///
/// `before` is the same log from before the installation, if there is one.
/// `None` means that the log does not say.
#[must_use]
pub fn installed(log: &str, before: &str) -> Option<bool> {
    let new = log.strip_prefix(before).unwrap_or(log);
    // TWRP writes this after every installation. With more than one, the text
    // of a failure could be in a language that is not in the list below.
    if new.matches("Install took ").count() > 1 {
        return None;
    }
    new.lines().rev().find_map(|line| {
        let status = line
            .split_once("Install from ADB complete")
            .and_then(|(_, rest)| rest.split_once("status"))
            .map(|(_, rest)| rest.trim_matches(|c: char| !c.is_ascii_digit()) == "0");
        let says = |texts: &[&str]| texts.iter().any(|text| line.contains(text));
        status.or_else(|| {
            if says(&[
                "process ended with ERROR",
                "process ended with signal",
                "Error installing zip file",
                "Zip signature verification failed",
                "Invalid zip file format",
                "Installation aborted",
            ]) {
                Some(false)
            } else {
                says(&["Updater process ended with RC=0"]).then_some(true)
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_tells_how_the_installation_ended() {
        for (log, result) in [
            (
                "I:Updater process ended with RC=0\nI:Install took 90 second(s).",
                Some(true),
            ),
            (
                "Updater process ended with ERROR: 7\nI:Install took 3 second(s).",
                Some(false),
            ),
            ("\nInstall from ADB complete (status: 0).\n", Some(true)),
            (
                "Install from ADB completed with status 1.\nInstallation aborted.",
                Some(false),
            ),
            ("Install from ADB complete (status: 2).", Some(false)),
            ("Finding update package...", None),
            ("", None),
        ] {
            assert_eq!(installed(log, ""), result, "{log}");
        }
    }

    #[test]
    fn an_earlier_installation_does_not_count() {
        let before = "Updater process ended with RC=0\nInstall took 9 second(s).\n";
        let after = format!("{before}erro desconhecido\nInstall took 1 second(s).\n");
        assert_eq!(installed(&after, before), None);
        // Without the log from before, two installations are one too many.
        assert_eq!(installed(&after, ""), None);
        let after = format!("{before}Updater process ended with ERROR: 1\n");
        assert_eq!(installed(&after, before), Some(false));
    }

    #[test]
    fn blocks_are_decimal_numbers() {
        assert_eq!(number(b"00000023").unwrap(), 23);
        assert!(number(b"0000002x").is_err());
    }
}
