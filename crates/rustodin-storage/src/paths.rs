use std::path::{Path, PathBuf};

/// An empty file with this name next to the program turns on portable mode.
const PORTABLE_MARKER: &str = "rustodin-portable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub root: PathBuf,
    pub portable: bool,
}

impl Paths {
    /// Portable when the marker is present, otherwise the system's folder for
    /// application data.
    #[must_use]
    pub fn detect() -> Self {
        if let Some(folder) = std::env::var_os("RUSTODIN_HOME").filter(|v| !v.is_empty()) {
            return Self {
                root: folder.into(),
                portable: false,
            };
        }
        let program = std::env::current_exe().ok();
        if let Some(root) = program
            .as_deref()
            .and_then(Path::parent)
            .and_then(portable_root)
        {
            return Self {
                root,
                portable: true,
            };
        }
        let root = directories::ProjectDirs::from("", "", "rustodin").map_or_else(
            || std::env::temp_dir().join("rustodin"),
            |dirs| dirs.data_dir().to_owned(),
        );
        Self {
            root,
            portable: false,
        }
    }

    /// The user's home folder, only so that it can be hidden from logs.
    #[must_use]
    pub fn home() -> Option<PathBuf> {
        directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_owned())
    }

    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            portable: false,
        }
    }

    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    #[must_use]
    pub fn history(&self) -> PathBuf {
        self.root.join("history.jsonl")
    }

    #[must_use]
    pub fn library(&self) -> PathBuf {
        self.root.join("library.json")
    }

    #[must_use]
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Locked while a physical device is in use.
    #[must_use]
    pub fn device_lock(&self) -> PathBuf {
        self.root.join("device.lock")
    }

    /// The connection on which the last session was opened.
    #[must_use]
    pub fn last_session(&self) -> PathBuf {
        self.root.join("last-session")
    }

    /// Where `adb` goes when the user asks Rustodin to download it.
    #[must_use]
    pub fn platform_tools(&self) -> PathBuf {
        self.root.join("platform-tools")
    }

    /// The folder where programs of this user put menu entries and icons.
    #[must_use]
    pub fn user_data() -> Option<PathBuf> {
        directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_owned())
    }

    #[must_use]
    pub fn samples(&self) -> PathBuf {
        self.root.join("samples")
    }
}

fn portable_root(folder: &Path) -> Option<PathBuf> {
    folder
        .join(PORTABLE_MARKER)
        .is_file()
        .then(|| folder.join("rustodin-data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_turns_portable_mode_on() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(portable_root(dir.path()), None);
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(
            portable_root(dir.path()),
            Some(dir.path().join("rustodin-data"))
        );
    }
}
