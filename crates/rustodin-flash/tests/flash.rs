//! From firmware files to a finished flash, on the simulated device.

#![allow(clippy::unwrap_used)]

use std::io::Write;

use rustodin_core::Slot;
use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode};
use rustodin_firmware::{FirmwareSet, Job, Package};
use rustodin_flash::{FlashPlan, Progress, Summary, prepare, run};
use rustodin_protocol::{After, Link, WriteAuthorization};
use rustodin_simulator::{Scenario, SimulatedDevice, partition_table, write_samples};
use tempfile::TempDir;

const MIB: u64 = 1024 * 1024;

fn firmware(corrupt: bool) -> (TempDir, FirmwareSet) {
    let dir = tempfile::tempdir().unwrap();
    let samples = write_samples(dir.path(), corrupt).unwrap();
    let mut set = FirmwareSet::new();
    for path in samples.default_choice() {
        set.place(Package::analyze(path, Job::quiet()).unwrap());
    }
    (dir, set)
}

fn flash(device: &SimulatedDevice, plan: &FlashPlan) -> Result<Summary, Box<Diagnosis>> {
    let session = Link::new(Box::new(device.connect())).begin().unwrap();
    run(
        session,
        plan,
        &WriteAuthorization::simulated(),
        After::Reboot,
        &mut |_| {},
    )
}

#[test]
fn a_complete_flash_writes_every_partition() {
    let (_dir, set) = firmware(false);
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    let device = SimulatedDevice::new(Scenario::Success).keep_data();
    let session = Link::new(Box::new(device.connect())).begin().unwrap();
    let (mut last, mut events) = (0, Vec::new());
    let summary = run(
        session,
        &plan,
        &WriteAuthorization::simulated(),
        After::Reboot,
        &mut |p| match p {
            Progress::Bytes { done, total, .. } => {
                assert!(done > last && done <= total);
                last = done;
            }
            Progress::Image { partition, .. } => events.push(partition.to_owned()),
            _ => {}
        },
    )
    .unwrap();

    assert_eq!(last, plan.total);
    assert_eq!(summary.bytes, plan.total);
    assert_eq!(summary.partitions, events);
    assert_eq!(events.len(), plan.items.len());
    assert!(summary.reboot_confirmed && device.rebooted());
    assert_eq!(device.announced_total(), Some(plan.total));
    assert_eq!(device.violations(), Vec::<String>::new());
    let written = device.written();
    assert!(written.values().all(|w| w.complete));
    // The device got the decompressed image, not the LZ4 stream.
    assert!(written["BOOT"].data.starts_with(b"ANDROID!"));
    assert!(!written.contains_key("USERDATA") && !written.contains_key("EFS"));
}

#[test]
fn an_interrupted_flash_says_what_was_written() {
    let (_dir, set) = firmware(false);
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    let cases = [
        (Scenario::Disconnect, ErrorCode::FlashInterrupted),
        (Scenario::Timeout, ErrorCode::FlashInterrupted),
        (Scenario::TransferError, ErrorCode::FlashWrite),
        (Scenario::VerificationFailure, ErrorCode::FlashAuth),
    ];
    for (scenario, code) in cases {
        let device = SimulatedDevice::new(scenario).fail_after(12 * MIB);
        let error = flash(&device, &plan).unwrap_err();
        assert_eq!(error.code, code, "{scenario:?}");
        let DeviceCondition::WriteStarted { completed, current } = &error.condition else {
            panic!("{scenario:?}: {:?}", error.condition);
        };
        assert!(completed.contains(&"BOOTLOADER".to_owned()));
        assert!(current.is_some() && !completed.contains(current.as_ref().unwrap()));
        assert!(!device.rebooted(), "a failed device must not be restarted");
    }
}

#[test]
fn damage_is_found_before_anything_is_written() {
    let (_dir, set) = firmware(true);
    let error = prepare(&set, &partition_table(), Job::quiet()).unwrap_err();
    assert_eq!(error.code, ErrorCode::FwChecksum);
    assert_eq!(error.condition, DeviceCondition::NotContacted);
}

#[test]
fn an_unchecked_package_is_refused() {
    let (_dir, mut set) = firmware(false);
    let path = set.slots[&Slot::Ap].path.clone();
    set.assign(Slot::Ap, Package::inspect(&path).unwrap());
    let error = prepare(&set, &partition_table(), Job::quiet()).unwrap_err();
    assert_eq!(error.code, ErrorCode::FwChecksum);
}

#[test]
fn an_image_without_a_partition_stops_the_preparation() {
    let (_dir, set) = firmware(false);
    let mut pit = partition_table();
    pit.entries.retain(|e| e.name != "OMR");
    assert_eq!(
        prepare(&set, &pit, Job::quiet()).unwrap_err().code,
        ErrorCode::PitUnmapped
    );
}

#[test]
fn a_file_changed_after_the_preparation_is_refused() {
    let (_dir, set) = firmware(false);
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    let path = &set.slots[&Slot::Cp].path;
    // The lock only advises on Unix and forbids on Windows. Either is fine.
    let changed = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(b"x"));
    let device = SimulatedDevice::new(Scenario::Success);
    let result = flash(&device, &plan);
    if changed.is_ok() {
        assert_eq!(result.unwrap_err().code, ErrorCode::IoChanged);
        assert_eq!(device.image_bytes(), 0);
    } else {
        result.unwrap();
    }
}

#[test]
fn old_devices_with_fixed_blocks_work_too() {
    let (_dir, set) = firmware(false);
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    let device = SimulatedDevice::new(Scenario::Success).legacy();
    flash(&device, &plan).unwrap();
    assert_eq!(device.violations(), Vec::<String>::new());
}

#[test]
fn a_device_that_wants_an_authentication_is_left_alone() {
    let (_dir, set) = firmware(false);
    let plan = prepare(&set, &partition_table(), Job::quiet()).unwrap();
    let device = SimulatedDevice::new(Scenario::Success).authenticated();
    let error = flash(&device, &plan).unwrap_err();
    assert_eq!(error.code, ErrorCode::DevProtocol);
    assert_eq!(error.condition, DeviceCondition::OnlyRead);
    assert_eq!((device.image_bytes(), device.announced_total()), (0, None));
}
