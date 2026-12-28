//! Finds firmware in a folder.

use std::path::{Path, PathBuf};

use crate::detect::{Format, HEAD_LEN};
use crate::{FirmwareError, Job, limits};

/// Lists files that look like firmware. Contents decide, except that raw
/// images need a familiar extension. Links are not followed.
///
/// One unreadable subfolder does not hide the rest. The errors come second.
pub fn find(
    root: &Path,
    job: Job<'_>,
) -> Result<(Vec<PathBuf>, Vec<FirmwareError>), FirmwareError> {
    let mut found = Vec::new();
    let mut closed = Vec::new();
    let mut folders = vec![(root.to_owned(), 0usize)];
    let mut seen = 0usize;
    while let Some((folder, depth)) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if depth == 0 => return Err(FirmwareError::io(&folder)(error)),
            Err(error) => {
                if !belongs_to_the_system(&folder) {
                    closed.push(FirmwareError::io(&folder)(error));
                }
                continue;
            }
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > limits::MAX_SCAN_FILES {
                return Err(FirmwareError::Limit(format!(
                    "more than {} files",
                    limits::MAX_SCAN_FILES
                )));
            }
            job.step(seen as u64, 0)?;
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < limits::MAX_SCAN_DEPTH {
                folders.push((entry.path(), depth + 1));
            } else if kind.is_file() && looks_like_firmware(&entry.path()) {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    Ok((found, closed))
}

/// Folders at the root of a disk that ordinary users cannot read, such as
/// `lost+found` and `.Trashes`.
fn belongs_to_the_system(folder: &Path) -> bool {
    let name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name.starts_with(['.', '$']) || ["lost+found", "System Volume Information"].contains(&name)
}

fn looks_like_firmware(path: &Path) -> bool {
    use std::io::Read;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let known = [".tar", ".tar.md5", ".md5", ".zip", ".pit", ".img", ".lz4"];
    if !known.iter().any(|suffix| name.ends_with(suffix)) {
        return false;
    }
    let mut head = Vec::new();
    let read =
        std::fs::File::open(path).and_then(|f| f.take(HEAD_LEN as u64).read_to_end(&mut head));
    match (read, Format::of(&head)) {
        // A package that is damaged or cannot be read is kept, so that loading it
        // says what is wrong instead of hiding that it is missing.
        (Err(_), _) | (_, Format::Unknown) => {
            name.contains(".tar") && crate::classify::kind_from_file_name(&name).is_some()
        }
        (_, Format::Zip) => crate::zipped::holds_firmware(path),
        _ => true,
    }
}
