//! The `adb` program, used only to start the server when the user asks.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::AdbError;

/// Looks in `PATH` and in the folders where the Android SDK is usually installed.
#[must_use]
pub fn find_program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "adb.exe" } else { "adb" };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .collect();
    for variable in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(root) = std::env::var_os(variable) {
            folders.push(Path::new(&root).join("platform-tools"));
        }
    }
    if let Some(home) = std::env::home_dir() {
        let sdk = if cfg!(windows) {
            "AppData/Local/Android/Sdk"
        } else if cfg!(target_os = "macos") {
            "Library/Android/sdk"
        } else {
            "Android/Sdk"
        };
        folders.push(home.join(sdk).join("platform-tools"));
    }
    folders
        .into_iter()
        .map(|folder| folder.join(name))
        .find(|file| file.is_file())
}

/// Runs `adb start-server`.
pub fn start_server(program: &Path) -> Result<(), AdbError> {
    let mut command = Command::new(program);
    command
        .arg("start-server")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(AdbError::NoServer(status.to_string())),
        Err(error) => Err(AdbError::NoServer(error.to_string())),
    }
}
