//! Packages that a recovery installs: `update.zip`, custom systems, add-ons.
//!
//! Only the table of contents and the description inside the file are read. The
//! recovery is the one that checks signatures, and nothing here replaces that.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

use crate::origin::{Evidence, split_codenames};
use crate::{FirmwareError, Fit, Origin, Ramdisk, Target, limits, zipped};

const METADATA: &str = "META-INF/com/android/metadata";
/// What runs in the recovery. The second one is of devices with two systems.
const PROGRAMS: [&str; 2] = ["META-INF/com/google/android/update-binary", "payload.bin"];
const MAX_METADATA: u64 = 256 * 1024;
/// Scripts that name the devices, for packages without a description.
const SCRIPT: &str = "META-INF/com/google/android/updater-script";
const ANY_KERNEL: &str = "anykernel.sh";
/// What the package of a custom recovery installs.
const RECOVERY: &str = "recovery.img";

/// What a package says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OtaPackage {
    pub path: PathBuf,
    pub len: u64,
    /// What it says about the devices it was made for.
    pub origin: Origin,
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
        let metadata = text_of(&mut archive, path, METADATA)?;
        let field = |name: &str| {
            metadata
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == name)
                .map(|(_, value)| value.trim())
                .filter(|value| !value.is_empty())
        };
        let mut declared = Vec::new();
        split_codenames(field("pre-device").unwrap_or_default(), &mut declared);
        let origin = origin(&mut archive, path, declared)?;
        Ok(Self {
            path: path.to_owned(),
            len,
            origin,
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

    /// Compares the package with the device. These packages are made for a
    /// codename, not for a model number.
    #[must_use]
    pub fn fit(&self, target: Option<&Target>) -> Fit {
        target.map_or(Fit::Unknown, |target| self.origin.fit(target, true))
    }
}

/// Reads a small text inside the ZIP. Empty when it is not there.
fn text_of(
    archive: &mut ZipArchive<impl Read + Seek>,
    path: &Path,
    name: &str,
) -> Result<String, FirmwareError> {
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(String::new()),
        Err(error) => return Err(FirmwareError::archive(path, error)),
    };
    let mut raw = Vec::new();
    entry
        .take(MAX_METADATA)
        .read_to_end(&mut raw)
        .map_err(|e| FirmwareError::archive(path, e))?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// Takes the devices out of a script.
type Reader = fn(&str) -> Vec<String>;

/// Finds the devices in the first place that names them: the description, the
/// scripts, or the recovery that the package installs.
fn origin(
    archive: &mut ZipArchive<impl Read + Seek>,
    path: &Path,
    declared: Vec<String>,
) -> Result<Origin, FirmwareError> {
    let mut origin = Origin::named(path);
    let mut place = METADATA;
    let mut codenames = declared;
    let scripts: [(&str, Reader); 2] = [(SCRIPT, asserted), (ANY_KERNEL, any_kernel)];
    for (name, read) in scripts {
        if codenames.is_empty() {
            place = name;
            codenames = read(&text_of(archive, path, name)?);
        }
    }
    if codenames.is_empty() {
        // Damage here is found by the recovery, which checks the whole ZIP.
        let ramdisk = archive
            .by_name(RECOVERY)
            .ok()
            .filter(|entry| entry.size() <= limits::MAX_PROBE)
            .and_then(Ramdisk::read);
        origin.learn(Evidence {
            codenames: ramdisk.map(|r| r.codenames()).unwrap_or_default(),
            ..Evidence::new(RECOVERY)
        });
    } else {
        origin.learn(Evidence {
            codenames,
            exhaustive: true,
            ..Evidence::new(place)
        });
    }
    Ok(origin)
}

/// Devices named by the checks of the installation script, which look like
/// `getprop("ro.product.device") == "r8q"`.
fn asserted(script: &str) -> Vec<String> {
    let mut found = Vec::new();
    for property in ["ro.product.device", "ro.build.product"] {
        for rest in script.split(property).skip(1) {
            // `") == "`, with or without spaces.
            let rest: &str = rest.trim_start_matches(['"', ')', ' ']);
            let Some(rest) = rest.strip_prefix("==") else {
                continue;
            };
            let name = rest.trim_start().strip_prefix('"');
            if let Some((name, _)) = name.and_then(|text| text.split_once('"')) {
                split_codenames(name, &mut found);
            }
        }
    }
    found
}

/// Devices in the script of AnyKernel, which only checks them when it is told
/// to.
fn any_kernel(script: &str) -> Vec<String> {
    let value = |line: &str| -> Option<(String, String)> {
        let (key, value) = line.split_once('=')?;
        let value = value.trim().trim_matches(['"', '\'', ';']);
        Some((key.trim().to_owned(), value.to_owned()))
    };
    let lines: Vec<_> = script.lines().filter_map(value).collect();
    let mut found = Vec::new();
    if lines.iter().any(|(k, v)| k == "do.devicecheck" && v == "1") {
        for (_, name) in lines.iter().filter(|(k, _)| k.starts_with("device.name")) {
            split_codenames(name, &mut found);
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

    fn fit(package: &OtaPackage, codenames: &str) -> Fit {
        let mut target = Target::default();
        split_codenames(codenames, &mut target.codenames);
        package.fit(Some(&target))
    }

    fn package(dir: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let files: Vec<_> = files.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
        package_of(dir, name, &files)
    }

    fn package_of(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for (name, data) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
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
        assert_eq!(package.origin.inside[0].codenames, ["r8q", "r8qxx"]);
        assert_eq!(package.security_patch.as_deref(), Some("2024-01-01"));
        assert!(package.wipes && !package.signed);
        assert_eq!(fit(&package, "R8Q"), Fit::Matches);
        assert_eq!(fit(&package, "a72q,r8q"), Fit::Matches);
        assert_eq!(fit(&package, "a72q"), Fit::OtherDevice);
        assert_eq!(package.fit(None), Fit::Unknown);
        assert_eq!(package.origin.made_for(None), "Galaxy S20 FE (r8q)");
    }

    #[test]
    fn the_file_name_is_only_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let path = package(dir.path(), "lineage-23.0-a14-r8q-signed.zip", &[PROGRAM]);
        let package = OtaPackage::read(&path).unwrap();
        assert_eq!(package.origin.named.codenames, ["r8q"]);
        assert_eq!(fit(&package, "r8q"), Fit::Named);
        assert_eq!(fit(&package, "a72q"), Fit::Doubtful);
    }

    #[test]
    fn the_scripts_and_the_recovery_name_the_device_too() {
        let dir = tempfile::tempdir().unwrap();
        let script = r#"assert(getprop("ro.product.device") == "r8q" ||
            getprop("ro.build.product") == "r8q" ||
            abort("E3004: This package is for device: r8q; this device is " +
            getprop("ro.product.device") + "."););"#;
        let kernel = "properties() { '\ndo.devicecheck=1\ndevice.name1=r8q\n\
                      device.name2=r8qxx\ndevice.name3=\n'; }\n";
        let image = crate::ramdisk::build_for_tests("ro.product.device=r8q\n", true);
        let image = image.as_slice();
        for (name, data) in [
            (SCRIPT, script.as_bytes()),
            (ANY_KERNEL, kernel.as_bytes()),
            (RECOVERY, image),
        ] {
            let program = (PROGRAM.0, PROGRAM.1.as_bytes());
            let path = package_of(dir.path(), "x.zip", &[program, (name, data)]);
            let package = OtaPackage::read(&path).unwrap();
            assert_eq!(fit(&package, "r8q"), Fit::Matches, "{name}");
            assert_eq!(fit(&package, "r9q"), Fit::OtherDevice, "{name}");
            assert_eq!(package.origin.place(None), name);
        }
        // It lists devices and says not to look at them.
        let kernel = kernel.replace("check=1", "check=0");
        assert!(any_kernel(&kernel).is_empty());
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
