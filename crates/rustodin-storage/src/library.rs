use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use rustodin_core::{FirmwareFact, FirmwareKind};
use rustodin_firmware::{Integrity, Package};
use serde::{Deserialize, Serialize};

/// What is remembered about a firmware file, so that it can be found again
/// without reading it. It is never used in place of a new analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub path: PathBuf,
    pub kind: FirmwareKind,
    pub len: u64,
    pub model: Option<String>,
    pub version: Option<String>,
    pub android: Option<String>,
    pub security_patch: Option<String>,
    /// The checksum matched when it was last verified.
    pub verified: bool,
    pub favorite: bool,
    pub seen: DateTime<Local>,
}

impl LibraryEntry {
    #[must_use]
    pub fn of(package: &Package) -> Self {
        let fact = |f| package.fact(f).map(|s| s.value.clone());
        Self {
            path: package.path.clone(),
            kind: package.kind.value,
            len: package.len,
            model: fact(FirmwareFact::Model),
            version: package.version.as_ref().map(|v| v.value.raw.clone()),
            android: fact(FirmwareFact::AndroidVersion),
            security_patch: fact(FirmwareFact::SecurityPatch),
            verified: matches!(package.integrity, Integrity::Verified { .. }),
            favorite: false,
            seen: Local::now(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub entries: Vec<LibraryEntry>,
}

impl Library {
    /// Adds or refreshes an entry, keeping the favorite mark.
    pub fn remember(&mut self, mut entry: LibraryEntry) {
        match self.entries.iter_mut().find(|e| e.path == entry.path) {
            Some(known) => {
                entry.favorite = known.favorite;
                // An inspection without a checksum does not undo a verification
                // of the same bytes.
                entry.verified |= known.verified && known.len == entry.len;
                *known = entry;
            }
            None => self.entries.push(entry),
        }
    }

    /// Removes the entry. The firmware file itself is not touched.
    pub fn forget(&mut self, path: &Path) {
        self.entries.retain(|e| e.path != path);
    }

    pub fn toggle_favorite(&mut self, path: &Path) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.path == path) {
            entry.favorite = !entry.favorite;
        }
    }

    /// Favorites first, then the most recent.
    #[must_use]
    pub fn sorted(&self) -> Vec<&LibraryEntry> {
        let mut entries: Vec<&LibraryEntry> = self.entries.iter().collect();
        entries.sort_by(|a, b| b.favorite.cmp(&a.favorite).then(b.seen.cmp(&a.seen)));
        entries
    }
}
