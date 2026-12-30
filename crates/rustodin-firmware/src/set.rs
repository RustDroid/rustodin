//! The packages selected for one operation.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rustodin_core::{FirmwareFact, FirmwareKind, FirmwareVersion, Slot, Sourced};
use rustodin_pit::Pit;

use crate::{Integrity, Package};

#[derive(Debug, Clone, Default)]
pub struct FirmwareSet {
    pub slots: BTreeMap<Slot, Package>,
    /// Packages that wanted a slot already taken.
    pub duplicates: Vec<(Slot, Package)>,
    /// Recognized files that fit no slot, such as a loose partition image.
    pub extras: Vec<Package>,
    /// A PIT loaded on its own or found inside the CSC package.
    pub pit: Option<(PathBuf, Pit)>,
}

/// What happened to a package given to [`FirmwareSet::place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    Slot(Slot),
    Duplicate(Slot),
    Pit,
    Extra,
}

impl FirmwareSet {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a package where its contents say it belongs.
    ///
    /// A folder usually holds both `CSC` and `HOME_CSC`. `HOME_CSC` keeps user
    /// data, so it wins, and the other is kept as an alternative.
    ///
    /// Images of a single partition all belong in AP. The name of the image
    /// decides where it is written, whatever the slot, so a second one borrows
    /// a slot that is free, as people do in Odin.
    pub fn place(&mut self, package: Package) -> Placed {
        if let Some(pit) = &package.pit {
            self.pit
                .get_or_insert_with(|| (package.path.clone(), pit.clone()));
        }
        if package.kind.value == FirmwareKind::Pit {
            return Placed::Pit;
        }
        let Some(slot) = package.kind.value.slot() else {
            self.extras.push(package);
            return Placed::Extra;
        };
        if let Some(placed) = self.share(&package) {
            return match placed {
                Placed::Duplicate(slot) => {
                    self.duplicates.push((slot, package));
                    placed
                }
                Placed::Slot(slot) => {
                    self.slots.insert(slot, package);
                    placed
                }
                other => other,
            };
        }
        if let Some(current) = self.slots.get(&slot) {
            if package.path == current.path {
                self.slots.insert(slot, package);
                return Placed::Slot(slot);
            }
            if let Some(natural) = current.kind.value.slot().filter(|s| *s != slot) {
                // It was only borrowed.
                if let Some(guest) = self.slots.insert(slot, package) {
                    self.duplicates.push((natural, guest));
                }
                return Placed::Slot(slot);
            }
            let upgrade = current.kind.value == FirmwareKind::Csc
                && package.kind.value == FirmwareKind::HomeCsc;
            if !upgrade {
                self.duplicates.push((slot, package));
                return Placed::Duplicate(slot);
            }
            if let Some(old) = self.slots.insert(slot, package) {
                self.duplicates.push((slot, old));
            }
            return Placed::Slot(slot);
        }
        self.slots.insert(slot, package);
        Placed::Slot(slot)
    }

    /// Where an image of a single partition goes when only such images were
    /// selected. Next to a firmware, which has its own images of everything,
    /// it does not get a slot by itself.
    fn share(&self, package: &Package) -> Option<Placed> {
        if !package.kind.value.is_single_partition() || !self.is_single_partition() {
            return None;
        }
        if let Some((slot, _)) = self.packages().find(|(_, p)| p.path == package.path) {
            return Some(Placed::Slot(slot));
        }
        // Only one image can be the last one written to a partition.
        if let Some((slot, _)) = self.packages().find(|(_, p)| p.overlaps(package)) {
            return Some(Placed::Duplicate(slot));
        }
        let free = |slot: &Slot| !self.slots.contains_key(slot);
        let mut slots = [Slot::Ap, Slot::UserData, Slot::Cp].into_iter();
        slots.find(free).map(Placed::Slot)
    }

    /// The package of a slot, unless it is an image of a single partition that
    /// borrowed it.
    #[must_use]
    pub fn stock(&self, slot: Slot) -> Option<&Package> {
        self.slots
            .get(&slot)
            .filter(|package| !package.kind.value.is_single_partition())
    }

    /// Loads a package into the slot the user chose, replacing what was there.
    pub fn assign(&mut self, slot: Slot, package: Package) {
        if let Some(pit) = &package.pit {
            self.pit
                .get_or_insert_with(|| (package.path.clone(), pit.clone()));
        }
        self.duplicates.retain(|(_, p)| p.path != package.path);
        // The same file in two slots would be written twice.
        self.slots.retain(|_, p| p.path != package.path);
        self.slots.insert(slot, package);
    }

    pub fn clear_slot(&mut self, slot: Slot) {
        if let Some(old) = self.slots.remove(&slot)
            && self.pit.as_ref().is_some_and(|(path, _)| *path == old.path)
        {
            self.pit = None;
        }
        self.duplicates.retain(|(s, _)| *s != slot);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn packages(&self) -> impl Iterator<Item = (Slot, &Package)> {
        self.slots.iter().map(|(slot, package)| (*slot, package))
    }

    /// The most reliable value any package offers. On a tie, AP speaks for the
    /// build as a whole, except about the bootloader.
    #[must_use]
    pub fn fact(&self, fact: FirmwareFact) -> Option<&Sourced<String>> {
        let order = match fact {
            FirmwareFact::BootloaderRevision => {
                [Slot::Bl, Slot::Ap, Slot::Csc, Slot::Cp, Slot::UserData]
            }
            FirmwareFact::Csc => [Slot::Csc, Slot::Ap, Slot::Bl, Slot::Cp, Slot::UserData],
            _ => [Slot::Ap, Slot::Bl, Slot::Csc, Slot::Cp, Slot::UserData],
        };
        let mut best: Option<&Sourced<String>> = None;
        for candidate in order.iter().filter_map(|s| self.slots.get(s)?.fact(fact)) {
            if best.is_none_or(|b| candidate.confidence > b.confidence) {
                best = Some(candidate);
            }
        }
        best
    }

    /// Version strings by slot.
    pub fn versions(&self) -> impl Iterator<Item = (Slot, &Sourced<FirmwareVersion>)> {
        self.packages()
            .filter_map(|(slot, package)| Some((slot, package.version.as_ref()?)))
    }

    #[must_use]
    pub fn total_len(&self) -> u64 {
        self.slots.values().map(|p| p.len).sum()
    }

    #[must_use]
    pub fn expanded_len(&self) -> Option<u64> {
        self.slots.values().map(Package::expanded_len).sum()
    }

    /// Only recovery or vbmeta was selected, not a firmware.
    #[must_use]
    pub fn is_single_partition(&self) -> bool {
        !self.is_empty()
            && self
                .slots
                .values()
                .all(|p| p.kind.value.is_single_partition())
    }

    /// Whether some image of a single partition has no signer block of Samsung,
    /// such as a custom recovery.
    #[must_use]
    pub fn has_custom_image(&self) -> bool {
        self.slots
            .values()
            .any(|p| p.kind.value.is_single_partition() && p.signed != Some(true))
    }

    /// Such images, and nothing from a firmware.
    #[must_use]
    pub fn is_custom_image(&self) -> bool {
        self.is_single_partition() && self.has_custom_image()
    }

    /// Nothing here is from Samsung: every file is a custom recovery or a
    /// vbmeta that was made or modified by someone else.
    #[must_use]
    pub fn has_only_custom_images(&self) -> bool {
        self.is_single_partition() && self.slots.values().all(|p| p.signed != Some(true))
    }

    /// Whether everything here looks like an official release: intact packages
    /// with a Samsung version, and signer blocks in the images that start the
    /// device. It proves nothing about the signatures, which only the
    /// bootloader verifies.
    #[must_use]
    pub fn looks_official(&self) -> bool {
        self.slots.values().any(|p| p.signed == Some(true))
            && self.slots.values().all(|p| {
                matches!(p.integrity, Integrity::Verified { .. })
                    && p.version.is_some()
                    && p.signed != Some(false)
                    && p.kind.value.slot().is_some()
                    && !p.kind.value.is_single_partition()
            })
    }

    /// Whether installing this set is expected to erase user data.
    #[must_use]
    pub fn erases_data(&self) -> bool {
        self.slots.values().any(|p| {
            matches!(p.kind.value, FirmwareKind::Csc | FirmwareKind::UserData)
                || p.flashable()
                    .any(|i| crate::classify::plain_name(&i.name).starts_with("userdata"))
        })
    }
}
