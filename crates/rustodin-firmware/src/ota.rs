//! Packages that a recovery installs: `update.zip`, custom systems, add-ons.
//!
//! Only the table of contents and the description inside the file are read. The
//! recovery is the one that checks signatures, and nothing here replaces that.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use rustodin_core::catalog;
use zip::result::ZipError;

use crate::{FirmwareError, zipped};

const METADATA: &str = "META-INF/com/android/metadata";
/// What runs in the recovery. The second one is of devices with two systems.
const PROGRAMS: [&str; 2] = ["META-INF/com/google/android/update-binary", "payload.bin"];
const MAX_METADATA: u64 = 256 * 1024;

/// What a package says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OtaPackage {
    pub path: PathBuf,
    pub len: u64,
    /// Codenames of the devices it was made for. Empty when it does not say.
    pub devices: Vec<String>,
    /// Known codenames in the file name. People rename files, so this is a hint.
    pub hinted: Vec<String>,
    /// Fingerprint of the system it installs.
    pub build: Option<String>,
    pub security_patch: Option<String>,
    /// It says that it erases the user's data.
    pub wipes: bool,
    /// It carries a signature of the whole file. Whose, only the recovery knows.
    pub signed: bool,
}

impl OtaPackage {
    pub fn read(path: &Path) -> Result<Self, FirmwareError> {
        let not_a_package = || FirmwareError::NotPackage(path.to_owned());
        let mut file = File::open(path).map_err(FirmwareError::io(path))?;
        let len = file.metadata().map_err(FirmwareError::io(path))?.len();
        let mut magic = [0u8; 4];
        if file.read_exact(&mut magic).is_err() || &magic != b"PK\x03\x04" {
            return Err(not_a_package());
        }
        let signed = is_signed(&mut file, len).map_err(FirmwareError::io(path))?;
        let mut archive = zipped::open(path)?;
        if !PROGRAMS.iter().any(|p| archive.index_for_name(p).is_some()) {
            return Err(not_a_package());
        }
        let metadata = match archive.by_name(METADATA) {
            Ok(entry) => {
                let mut text = String::new();
                entry
                    .take(MAX_METADATA)
                    .read_to_string(&mut text)
                    .map_err(|e| FirmwareError::archive(path, e))?;
                text
            }
            Err(ZipError::FileNotFound) => String::new(),
            Err(error) => return Err(FirmwareError::archive(path, error)),
        };
        let field = |name: &str| {
            metadata
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == name)
                .map(|(_, value)| value.trim())
                .filter(|value| !value.is_empty())
        };
        let devices = field("pre-device")
            .into_iter()
            .flat_map(|names| names.split(['|', ',']))
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        Ok(Self {
            path: path.to_owned(),
            len,
            devices,
            hinted: hinted(path),
            build: field("post-build").map(str::to_owned),
            security_patch: field("post-security-patch-level").map(str::to_owned),
            wipes: field("ota-wipe") == Some("yes"),
            signed,
        })
    }

    #[must_use]
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    /// The devices it is for, with their commercial names when they are known.
    #[must_use]
    pub fn devices_text(&self) -> String {
        let names = if self.devices.is_empty() {
            &self.hinted
        } else {
            &self.devices
        };
        let names: Vec<String> = names
            .iter()
            .map(|codename| match catalog::name_of_codename(codename) {
                Some(name) => format!("{name} ({codename})"),
                None => codename.clone(),
            })
            .collect();
        names.join(", ")
    }

    /// Compares the package with the codename of the device, which can be a
    /// list of codenames separated by commas.
    #[must_use]
    pub fn fit(&self, codename: Option<&str>) -> Fit {
        let own: Vec<&str> = codename
            .into_iter()
            .flat_map(|names| names.split(','))
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        let shares = |names: &[String]| {
            names
                .iter()
                .any(|name| own.iter().any(|o| o.eq_ignore_ascii_case(name)))
        };
        if own.is_empty() {
            Fit::Unknown
        } else if shares(&self.devices) {
            Fit::Matches
        } else if !self.devices.is_empty() {
            Fit::OtherDevice
        } else if self.hinted.is_empty() {
            Fit::Unknown
        } else if shares(&self.hinted) {
            Fit::Named
        } else {
            Fit::Doubtful
        }
    }
}

/// Whether a package is for a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The package names this device.
    Matches,
    /// Only the file name does.
    Named,
    /// Neither the package nor the device says enough.
    Unknown,
    /// The file name is about another device.
    Doubtful,
    /// The package names other devices and not this one.
    OtherDevice,
}

impl Fit {
    /// Translation key of a sentence. It takes `devices`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Matches => "sideload.fit.matches",
            Self::Named => "sideload.fit.named",
            Self::Unknown => "sideload.fit.unknown",
            Self::Doubtful => "sideload.fit.doubtful",
            Self::OtherDevice => "sideload.fit.other_device",
        }
    }
}

/// Codenames of Samsung devices in the name of the file.
fn hinted(path: &Path) -> Vec<String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut found = Vec::new();
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let word = word.to_ascii_lowercase();
        // `a14` is a codename and also how people write Android 14.
        if word.len() >= 3
            && word.ends_with(|c: char| c.is_ascii_alphabetic())
            && word.contains(|c: char| c.is_ascii_digit())
            && catalog::by_codename(&word).next().is_some()
            && !found.contains(&word)
        {
            found.push(word);
        }
    }
    found
}

/// Recoveries look for the signature in the comment at the end of the ZIP,
/// which ends with `[start: u16] FF FF [length of the comment: u16]`.
fn is_signed(file: &mut (impl Read + Seek), len: u64) -> std::io::Result<bool> {
    /// Without a comment, the end of a ZIP has this size.
    const END: u64 = 22;
    let mut footer = [0u8; 6];
    if len < END + footer.len() as u64 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-(footer.len() as i64)))?;
    file.read_exact(&mut footer)?;
    let [start_low, start_high, 0xFF, 0xFF, len_low, len_high] = footer else {
        return Ok(false);
    };
    let start = u64::from(u16::from_le_bytes([start_low, start_high]));
    let comment = u64::from(u16::from_le_bytes([len_low, len_high]));
    if start <= footer.len() as u64 || start > comment || len < END + comment {
        return Ok(false);
    }
    let mut magic = [0u8; 4];
    file.seek(SeekFrom::Start(len - END - comment))?;
    file.read_exact(&mut magic)?;
    Ok(&magic == b"PK\x05\x06")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn package(dir: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    const PROGRAM: (&str, &str) = ("META-INF/com/google/android/update-binary", "#!/sbin/sh");

    #[test]
    fn reads_what_the_package_says() {
        let dir = tempfile::tempdir().unwrap();
        let text = "ota-type=BLOCK\npre-device=r8q|r8qxx\nota-wipe=yes\n\
                    post-build=samsung/r8qxx/r8q:13/TP1A/G780GXXU5EWK1:user/release-keys\n\
                    post-security-patch-level=2024-01-01\n";
        let path = package(dir.path(), "update.zip", &[PROGRAM, (METADATA, text)]);
        let package = OtaPackage::read(&path).unwrap();
        assert_eq!(package.devices, ["r8q", "r8qxx"]);
        assert_eq!(package.security_patch.as_deref(), Some("2024-01-01"));
        assert!(package.wipes && !package.signed);
        assert_eq!(package.fit(Some("R8Q")), Fit::Matches);
        assert_eq!(package.fit(Some("a72q,r8q")), Fit::Matches);
        assert_eq!(package.fit(Some("a72q")), Fit::OtherDevice);
        assert_eq!(package.fit(None), Fit::Unknown);
        assert_eq!(package.devices_text(), "Galaxy S20 FE (r8q), r8qxx");
    }

    #[test]
    fn the_file_name_is_only_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let path = package(dir.path(), "lineage-23.0-a14-r8q-signed.zip", &[PROGRAM]);
        let package = OtaPackage::read(&path).unwrap();
        assert_eq!(package.hinted, ["r8q"]);
        assert_eq!(package.fit(Some("r8q")), Fit::Named);
        assert_eq!(package.fit(Some("a72q")), Fit::Doubtful);
    }

    #[test]
    fn anything_else_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let odin = package(dir.path(), "fw.zip", &[("AP_G780G.tar.md5", "")]);
        let text = dir.path().join("AP.tar.md5");
        std::fs::write(&text, "not a zip").unwrap();
        for path in [odin, text] {
            assert!(matches!(
                OtaPackage::read(&path),
                Err(FirmwareError::NotPackage(_))
            ));
        }
    }

    #[test]
    fn finds_the_signature_of_the_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = package(dir.path(), "signed.zip", &[PROGRAM]);
        let mut data = std::fs::read(&path).unwrap();
        // The comment holds a message, the signature and the footer.
        let comment = [vec![0u8; 300], vec![200, 0, 0xFF, 0xFF, 50, 1]].concat();
        let end = data.len();
        data[end - 2..].copy_from_slice(&(comment.len() as u16).to_le_bytes());
        data.extend(&comment);
        std::fs::write(&path, &data).unwrap();
        assert!(OtaPackage::read(&path).unwrap().signed);
    }
}
