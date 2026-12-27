//! Getting `adb` from Google, only when the user asks for it.
//!
//! The version is fixed, and so is the SHA-256 of the file: whatever arrives is
//! used only if it is exactly the release that was reviewed. The transfer is
//! done by `curl`, which Windows, macOS and nearly every Linux include.

use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::AdbError;
use crate::program::{NAME, hide_console};

/// The terms Google asks people to accept before the download.
pub const TERMS: &str = "https://developer.android.com/studio/terms";

/// One release of the Android platform tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    pub version: &'static str,
    pub url: &'static str,
    pub size: u64,
    sha256: &'static str,
    /// The files `adb` needs. The rest of the archive is left out.
    files: &'static [&'static str],
}

/// The release for this computer. Google has none for Linux on ARM64.
#[must_use]
pub const fn release() -> Option<Release> {
    if cfg!(windows) {
        // Windows on ARM64 runs it as well.
        Some(Release {
            version: "37.0.3",
            url: "https://dl.google.com/android/repository/platform-tools_r37.0.3-win.zip",
            size: 8_188_601,
            sha256: "89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d",
            files: &["adb.exe", "AdbWinApi.dll", "AdbWinUsbApi.dll", "NOTICE.txt"],
        })
    } else if cfg!(target_os = "macos") {
        Some(Release {
            version: "37.0.3",
            url: "https://dl.google.com/android/repository/platform-tools_r37.0.3-darwin.zip",
            size: 16_597_626,
            sha256: "df21339b9371fef9b19264404338dc686f59a88a1dce634b963da344909001d6",
            files: &["adb", "lib64/libc++.dylib", "NOTICE.txt"],
        })
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(Release {
            version: "37.0.3",
            url: "https://dl.google.com/android/repository/platform-tools_r37.0.3-linux.zip",
            size: 9_571_024,
            sha256: "214548146cadb2ca3508143d8a1d4be4c59de5bb837253e3ede89ed74cf450d1",
            files: &["adb", "lib64/libc++.so", "NOTICE.txt"],
        })
    } else {
        None
    }
}

/// Downloads the release into `folder` and returns the path of `adb`.
///
/// `done` counts the bytes received. Setting `cancel` stops the transfer.
pub fn download(
    release: &Release,
    folder: &Path,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> Result<PathBuf, AdbError> {
    let failed = |error: std::io::Error| AdbError::Download(error.to_string());
    fs::create_dir_all(folder).map_err(failed)?;
    let archive = folder.join("platform-tools.zip.partial");
    let result = transfer(release, &archive, done, cancel).and_then(|()| {
        let data = fs::read(&archive).map_err(failed)?;
        unpack(release, &data, folder)
    });
    // Only the file created a moment ago is removed.
    let _ = fs::remove_file(&archive);
    result.map(|()| folder.join(NAME))
}

fn transfer(
    release: &Release,
    archive: &Path,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> Result<(), AdbError> {
    let failed = |error: std::io::Error| AdbError::Download(error.to_string());
    let mut command = Command::new(curl());
    command
        // First of all: ignore the configuration file of the user.
        .arg("--disable")
        .args(["--fail", "--silent", "--show-error", "--proto", "=https"])
        .args(["--connect-timeout", "20", "--max-time", "900"])
        .args(["--max-filesize", &release.size.to_string()])
        .arg("--output")
        .arg(archive)
        .arg(release.url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| AdbError::Download(format!("curl: {error}")))?;
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AdbError::Cancelled);
        }
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        let received = fs::metadata(archive).map_or(0, |m| m.len());
        done.store(received, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(100));
    };
    if status.success() {
        return Ok(());
    }
    let mut reason = String::new();
    if let Some(output) = child.stderr.take() {
        let _ = output.take(4096).read_to_string(&mut reason);
    }
    let reason = reason.trim();
    Err(AdbError::Download(if reason.is_empty() {
        format!("curl: {status}")
    } else {
        reason.to_owned()
    }))
}

/// On Windows the one of the system, never another found first in `PATH`.
fn curl() -> PathBuf {
    if cfg!(windows)
        && let Some(root) = std::env::var_os("SystemRoot")
    {
        return Path::new(&root).join("System32").join("curl.exe");
    }
    PathBuf::from("curl")
}

fn unpack(release: &Release, data: &[u8], folder: &Path) -> Result<(), AdbError> {
    /// Far more than any of these files.
    const MAX_FILE: u64 = 64 * 1024 * 1024;
    let digest = Sha256::digest(data);
    if rustodin_core::format::hex(&digest) != release.sha256 {
        return Err(AdbError::Download(format!(
            "the file is not the expected release ({} bytes)",
            data.len()
        )));
    }
    let failed = |error: std::io::Error| AdbError::Download(error.to_string());
    let broken = |error: zip::result::ZipError| AdbError::Download(error.to_string());
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(broken)?;
    for name in release.files {
        let entry = archive
            .by_name(&format!("platform-tools/{name}"))
            .map_err(broken)?;
        let target = folder.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        // Written beside it first, so that `adb` is never half there.
        let partial = folder.join("file.partial");
        let mut file = File::create(&partial).map_err(failed)?;
        std::io::copy(&mut entry.take(MAX_FILE), &mut file).map_err(failed)?;
        #[cfg(unix)]
        if *name == NAME {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o755))
                .map_err(failed)?;
        }
        drop(file);
        fs::rename(&partial, &target).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_file_is_never_used() {
        let folder = std::env::temp_dir().join(format!("rustodin-adb-{}", std::process::id()));
        let release = Release {
            version: "0",
            url: "https://localhost/",
            size: 4,
            sha256: "00",
            files: &["adb"],
        };
        let error = unpack(&release, b"data", &folder).unwrap_err();
        assert!(error.to_string().contains("not the expected release"));
        assert!(!folder.exists());
    }

    #[test]
    fn the_releases_come_from_google_over_https() {
        if let Some(release) = release() {
            assert!(release.url.starts_with("https://dl.google.com/android/"));
            assert!(release.url.contains(release.version));
            assert!(release.files.contains(&NAME));
            assert_eq!(release.sha256.len(), 64);
        }
    }

    /// Uses the network, so it runs only when asked for.
    #[test]
    #[ignore = "downloads the platform tools from Google"]
    fn downloads_a_program_that_runs() {
        let Some(release) = release() else { return };
        let folder = std::env::temp_dir().join(format!("rustodin-tools-{}", std::process::id()));
        let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
        let program = download(&release, &folder, &done, &cancel).unwrap();
        let output = Command::new(&program).arg("version").output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        fs::remove_dir_all(&folder).unwrap();
        assert!(text.contains(release.version), "{text}");
    }
}
