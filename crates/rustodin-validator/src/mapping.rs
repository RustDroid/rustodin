//! Decides which partition each image belongs to.

use rustodin_core::Slot;
use rustodin_firmware::{FirmwareSet, classify::plain_name};
use rustodin_pit::Pit;
use serde::Serialize;

/// An image with a confirmed destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Planned {
    pub slot: Slot,
    /// Name inside the package.
    pub file: String,
    pub partition: String,
    /// Identifier in the PIT.
    pub partition_id: u32,
    /// Bytes after decompression, when the package records it.
    pub len: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Mapping {
    pub planned: Vec<Planned>,
    /// Images the partition table has no place for.
    pub unmapped: Vec<(Slot, String)>,
    /// Images that cannot fit, with the size and the largest possible capacity.
    pub too_large: Vec<(String, u64, u64)>,
    /// Partitions that two packages want to write.
    pub conflicts: Vec<String>,
    /// Partitions with a second copy on the device, which is not written.
    pub copies: Vec<String>,
}

impl Mapping {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unmapped.is_empty() && self.too_large.is_empty() && !self.planned.is_empty()
    }
}

/// Matches the images of a set with a partition table, in flashing order.
#[must_use]
pub fn map_images(set: &FirmwareSet, pit: &Pit) -> Mapping {
    let mut mapping = Mapping::default();
    for (slot, package) in set.packages() {
        for image in package.flashable() {
            let Some(entry) = pit.target_for(plain_name(&image.name)) else {
                mapping.unmapped.push((slot, image.name.clone()));
                continue;
            };
            // The file size of a sparse image is a lower bound of what it needs.
            let capacity = entry.capacity_upper_bound(pit.version);
            if let (Some(len), Some(capacity)) = (image.image_len, capacity)
                && len > capacity
            {
                mapping.too_large.push((image.name.clone(), len, capacity));
            }
            // Stock packages repeat `vbmeta.img` in BL and AP, so writing one
            // partition twice is legitimate. It is still worth a remark.
            if mapping.planned.iter().any(|p| p.partition_id == entry.id) {
                mapping.conflicts.push(entry.name.clone());
            } else if pit.has_copy(entry) {
                mapping.copies.push(entry.name.clone());
            }
            mapping.planned.push(Planned {
                slot,
                file: image.name.clone(),
                partition: entry.name.clone(),
                partition_id: entry.id,
                len: image.image_len,
            });
        }
    }
    mapping
}
