//! Firmware downloaded as a ZIP.
//!
//! Packages inside a ZIP are extracted to a folder chosen by the user before
//! analysis, because a flash needs to read them at random positions.

use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::{FirmwareError, Job, limits};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub index: usize,
    /// File name only. Folders inside the ZIP are ignored.
    pub name: String,
    pub len: u64,
}

pub(crate) fn open(path: &Path) -> Result<ZipArchive<BufReader<File>>, FirmwareError> {
    let file = File::open(path).map_err(FirmwareError::io(path))?;
    ZipArchive::new(BufReader::new(file)).map_err(|e| FirmwareError::archive(path, e))
}

/// Lists the firmware packages inside a ZIP.
pub fn members(path: &Path) -> Result<Vec<Member>, FirmwareError> {
    let mut archive = open(path)?;
    if archive.len() > limits::MAX_ENTRIES {
        return Err(FirmwareError::Limit(format!(
            "more than {} files in the archive",
            limits::MAX_ENTRIES
        )));
    }
    let mut found = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|e| FirmwareError::archive(path, e))?;
        if !entry.is_file() {
            continue;
        }
        let raw = String::from_utf8_lossy(entry.name_raw()).into_owned();
        if entry.enclosed_name().is_none() {
            return Err(FirmwareError::UnsafeName(raw));
        }
        // Taking the last component makes the destination flat and safe.
        let name = raw
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        let lower = name.to_ascii_lowercase();
        if ![".tar", ".tar.md5", ".pit", ".img", ".lz4"]
            .iter()
            .any(|s| lower.ends_with(s))
        {
            continue;
        }
        if entry.encrypted() {
            return Err(FirmwareError::Encrypted);
        }
        if name.chars().any(|c| c.is_control() || c == ':') || name.starts_with('.') {
            return Err(FirmwareError::UnsafeName(raw));
        }
        if found
            .iter()
            .any(|m: &Member| m.name.eq_ignore_ascii_case(&name))
        {
            return Err(FirmwareError::archive(
                path,
                format!("{name} appears twice"),
            ));
        }
        found.push(Member {
            index,
            name,
            len: entry.size(),
        });
    }
    Ok(found)
}

pub(crate) fn holds_firmware(path: &Path) -> bool {
    members(path).is_ok_and(|m| {
        m.iter()
            .any(|m| !m.name.to_ascii_lowercase().ends_with(".img"))
    })
}

/// Extracts the firmware packages into `folder`. Existing files are kept: a
/// complete one of the same size is reused, anything else is an error.
pub fn extract(path: &Path, folder: &Path, job: Job<'_>) -> Result<Vec<PathBuf>, FirmwareError> {
    let members = members(path)?;
    let total: u64 = members.iter().map(|m| m.len).sum();
    fs::create_dir_all(folder).map_err(FirmwareError::io(folder))?;
    let available = fs4::available_space(folder).map_err(FirmwareError::io(folder))?;
    if available < total {
        return Err(FirmwareError::Space {
            needed: total,
            available,
        });
    }
    let mut archive = open(path)?;
    let mut done = 0u64;
    let mut out = Vec::with_capacity(members.len());
    for member in &members {
        let target = folder.join(&member.name);
        if fs::metadata(&target).is_ok_and(|m| m.is_file() && m.len() == member.len) {
            done += member.len;
            out.push(target);
            continue;
        }
        let entry = archive
            .by_index(member.index)
            .map_err(|e| FirmwareError::archive(path, e))?;
        let partial = folder.join(format!("{}.partial", member.name));
        let result = copy_member(entry, &partial, member, &mut done, total, job)
            .map_err(|e| match e {
                FirmwareError::Io { source, .. }
                    if source.kind() == std::io::ErrorKind::InvalidData =>
                {
                    FirmwareError::archive(path, format!("{}: {source}", member.name))
                }
                other => other,
            })
            .and_then(|()| {
                if target.exists() {
                    return Err(FirmwareError::archive(
                        &target,
                        "a different file with this name exists",
                    ));
                }
                fs::rename(&partial, &target).map_err(FirmwareError::io(&target))
            });
        if let Err(error) = result {
            // Only the file created a moment ago is removed.
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
        out.push(target);
    }
    Ok(out)
}

fn copy_member(
    entry: impl Read,
    partial: &Path,
    member: &Member,
    done: &mut u64,
    total: u64,
    job: Job<'_>,
) -> Result<(), FirmwareError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(partial)
        .map_err(FirmwareError::io(partial))?;
    let mut buffer = vec![0u8; limits::BLOCK];
    // One byte beyond the declared size is enough to notice a lie.
    let mut entry = entry.take(member.len + 1);
    let mut written = 0u64;
    loop {
        let read = entry
            .read(&mut buffer)
            .map_err(FirmwareError::io(partial))?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > member.len {
            return Err(FirmwareError::Limit(format!(
                "{} is larger than declared",
                member.name
            )));
        }
        file.write_all(&buffer[..read])
            .map_err(FirmwareError::io(partial))?;
        *done += read as u64;
        job.step(*done, total)?;
    }
    if written != member.len {
        return Err(FirmwareError::Short {
            image: member.name.clone(),
            expected: member.len,
            found: written,
        });
    }
    file.sync_all().map_err(FirmwareError::io(partial))
}
