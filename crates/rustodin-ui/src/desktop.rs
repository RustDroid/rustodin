//! What the desktop does for Rustodin: showing a folder, and the entry in the
//! applications menu for people who use the AppImage.
//!
//! On Wayland a window cannot bring its own icon: the desktop takes it from the
//! menu entry with the name of the program. The packages install one. An
//! AppImage has nobody to do that, so the user is asked once.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rustodin_storage::Paths;

/// Opens a folder in the file manager.
pub(crate) fn open_folder(folder: &Path) -> io::Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(program).arg(folder).spawn()?;
    // Somebody has to wait for it, or it stays in the list of processes.
    std::thread::spawn(move || child.wait());
    Ok(())
}

const FILE: &str = "applications/rustodin.desktop";
const TEMPLATE: &str = include_str!("../../../packaging/linux/rustodin.desktop");
/// Tells an entry written here from one that the user or a package made.
const MARK: &str = "X-Rustodin-AppImage=true";
const ICONS: [(&str, &[u8]); 2] = [
    ("icons/hicolor/128x128/apps/rustodin.png", crate::ICON),
    (
        "icons/hicolor/256x256/apps/rustodin.png",
        include_bytes!("../../../assets/icons/rustodin-256.png"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryState {
    Missing,
    /// Written by Rustodin.
    Ours,
    /// It belongs to a package or to the user, and is left alone.
    Other,
}

/// The menu entry of the AppImage that is running.
#[derive(Debug, Clone)]
pub(crate) struct MenuEntry {
    program: PathBuf,
    /// Usually `~/.local/share`.
    data: PathBuf,
}

impl MenuEntry {
    /// `None` when this is not an AppImage.
    pub(crate) fn for_this_program() -> Option<Self> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let program = PathBuf::from(std::env::var_os("APPIMAGE")?);
        // A program started by some other AppImage inherits its variables.
        let mounted = PathBuf::from(std::env::var_os("APPDIR")?);
        let inside = std::env::current_exe().ok()?.starts_with(mounted);
        inside.then_some(Self {
            program,
            data: Paths::user_data()?,
        })
    }

    pub(crate) fn state(&self) -> EntryState {
        match fs::read_to_string(self.data.join(FILE)) {
            Ok(text) if text.lines().any(|line| line == MARK) => EntryState::Ours,
            Ok(_) => EntryState::Other,
            Err(_) if installed_for_everyone() => EntryState::Other,
            Err(_) => EntryState::Missing,
        }
    }

    /// Creates the entry and its icons, or updates the ones created before.
    pub(crate) fn add(&self) -> io::Result<()> {
        if self.state() == EntryState::Other {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let text = self.text()?;
        for (name, image) in ICONS {
            write(&self.data.join(name), image)?;
        }
        write(&self.data.join(FILE), text.as_bytes())
    }

    /// Follows an AppImage that was moved or replaced by a newer one.
    pub(crate) fn follow(&self) -> io::Result<()> {
        if self.state() != EntryState::Ours {
            return Ok(());
        }
        let current = fs::read_to_string(self.data.join(FILE))?;
        if current == self.text()? {
            Ok(())
        } else {
            self.add()
        }
    }

    pub(crate) fn remove(&self) -> io::Result<()> {
        if self.state() != EntryState::Ours {
            return Ok(());
        }
        for (name, image) in ICONS {
            let path = self.data.join(name);
            // An icon that someone replaced is not ours anymore.
            if fs::read(&path).is_ok_and(|found| found == image) {
                fs::remove_file(path)?;
            }
        }
        fs::remove_file(self.data.join(FILE))
    }

    fn text(&self) -> io::Result<String> {
        let program = self
            .program
            .to_str()
            .filter(|path| !path.contains(char::is_control))
            .ok_or(io::ErrorKind::InvalidFilename)?;
        let mut text = String::new();
        for line in TEMPLATE.lines() {
            if line.starts_with("Exec=") {
                text.push_str(&format!("Exec={}\n", quoted(program)));
                // Hides the entry once the AppImage is gone.
                text.push_str(&format!("TryExec={}\n", program.replace('\\', "\\\\")));
            } else {
                text.push_str(line);
                text.push('\n');
            }
        }
        text.push_str(MARK);
        text.push('\n');
        Ok(text)
    }
}

/// One argument of `Exec`, as the Desktop Entry Specification wants it. Escapes
/// go through two rules there, so each backslash is written twice.
fn quoted(argument: &str) -> String {
    let mut out = String::from("\"");
    for letter in argument.chars() {
        match letter {
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(letter);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(letter),
        }
    }
    out.push('"');
    out
}

fn installed_for_everyone() -> bool {
    let folders = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|list| !list.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    std::env::split_paths(&folders).any(|folder| folder.join(FILE).exists())
}

fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(folder: &Path, program: &str) -> MenuEntry {
        MenuEntry {
            program: program.into(),
            data: folder.to_owned(),
        }
    }

    #[test]
    fn the_entry_is_created_followed_and_removed() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let first = entry(folder.path(), "/home/me/Rustodin.AppImage");
        first.add().unwrap();
        assert_eq!(first.state(), EntryState::Ours);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\nExec=\"/home/me/Rustodin.AppImage\"\n"));
        assert!(text.contains("\nIcon=rustodin\n"));

        let moved = entry(folder.path(), "/opt/my apps/Rustodin.AppImage");
        moved.follow().unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\nExec=\"/opt/my apps/Rustodin.AppImage\"\n"));

        moved.remove().unwrap();
        assert!(!file.exists());
        assert!(!folder.path().join(ICONS[0].0).exists());
    }

    #[test]
    fn an_entry_made_by_someone_else_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        write(&file, b"[Desktop Entry]\nName=Mine\n").unwrap();
        let entry = entry(folder.path(), "/x");
        assert_eq!(entry.state(), EntryState::Other);
        assert!(entry.add().is_err());
        entry.follow().unwrap();
        entry.remove().unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("Mine"));
    }

    #[test]
    fn special_characters_are_escaped() {
        assert_eq!(quoted("/a b/100%"), "\"/a b/100%%\"");
        assert_eq!(quoted(r#"/$x"\"#), r#""/\\$x\\"\\\\""#);
    }
}
