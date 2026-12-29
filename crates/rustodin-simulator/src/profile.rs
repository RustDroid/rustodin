//! The fictional device. No Samsung product uses this model number.

use rustodin_core::{Confidence, ConnectionMode, DeviceFact, DeviceProfile, Source};
use rustodin_pit::{BinaryType, Pit, PitEntry, PitVersion};

use crate::Scenario;

pub const MODEL: &str = "SM-T000X";

/// Number of the simulated unit. Like a real one, it must not reach a log.
pub const UNIT: &str = "CESIMULATED0001";
/// Version of the generated sample firmware.
pub const VERSION: &str = "T000XXXU3BWK5";

/// What the interface knows about the simulated device.
#[must_use]
pub fn profile(scenario: Scenario) -> DeviceProfile {
    let other = scenario == Scenario::IncompatibleFirmware;
    let mut profile = DeviceProfile::new(ConnectionMode::Download);
    profile.simulated = true;
    let facts = [
        (DeviceFact::Manufacturer, "Rustodin"),
        (DeviceFact::MarketingName, "Rustodin Simulator"),
        (DeviceFact::Model, if other { "SM-T000Y" } else { MODEL }),
        (DeviceFact::Codename, "simdev"),
        (DeviceFact::Architecture, "arm64-v8a"),
        (DeviceFact::AndroidVersion, "14"),
        (DeviceFact::SecurityPatch, "2023-10-01"),
        (
            DeviceFact::Bootloader,
            if other {
                "T000YXXU3AWJ1"
            } else {
                "T000XXXU3AWJ1"
            },
        ),
        (DeviceFact::BootloaderRevision, "3"),
        (DeviceFact::Csc, "SIM/OXM"),
        (
            DeviceFact::BootloaderLock,
            if scenario == Scenario::UnlockedBootloader {
                "unlocked"
            } else {
                "locked"
            },
        ),
        (DeviceFact::BatteryLevel, "83%"),
        (DeviceFact::Serial, "RSIM0000000"),
    ];
    for (fact, value) in facts {
        profile.set(fact, value, Source::Simulator, Confidence::High);
    }
    profile
}

/// The partition table of the simulated device.
#[must_use]
pub fn partition_table() -> Pit {
    const TABLE: [(&str, &str, BinaryType, u32); 12] = [
        ("BOOTLOADER", "sboot.bin", BinaryType::Ap, 1024),
        ("PARAM", "param.bin", BinaryType::Ap, 256),
        ("CM", "cm.bin", BinaryType::Ap, 256),
        ("BOOT", "boot.img", BinaryType::Ap, 2048),
        ("RECOVERY", "recovery.img", BinaryType::Ap, 2048),
        ("VBMETA", "vbmeta.img", BinaryType::Ap, 16),
        ("SUPER", "super.img", BinaryType::Ap, 65_536),
        ("RADIO", "modem.bin", BinaryType::Cp, 4096),
        ("CACHE", "cache.img", BinaryType::Ap, 4096),
        ("OMR", "omr.img", BinaryType::Ap, 4096),
        ("EFS", "", BinaryType::Ap, 2048),
        ("USERDATA", "userdata.img", BinaryType::Ap, 0),
    ];
    let mut start = 0;
    let entries = TABLE
        .iter()
        .zip(1u32..)
        .map(|((name, file, binary_type, blocks), id)| {
            let entry = PitEntry {
                binary_type: *binary_type,
                device_type: 2,
                id,
                attributes: 5,
                update_attributes: 1,
                block_size_or_start: start,
                block_count: *blocks,
                file_offset: 0,
                file_size: 0,
                name: (*name).to_owned(),
                file_name: (*file).to_owned(),
                delta_name: String::new(),
            };
            start += blocks;
            entry
        })
        .collect();
    Pit {
        version: PitVersion::V2,
        gang_name: "COM_TAR2".into(),
        project_name: "SIMDEV".into(),
        reserved: 0,
        entries,
        signer: None,
    }
}
