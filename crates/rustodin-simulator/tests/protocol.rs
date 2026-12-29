//! Drives the real protocol code against the simulated device.

#![allow(clippy::unwrap_used)]

use rustodin_protocol::{
    After, DeviceFailure, HardwareConsent, Link, ProtocolError, Session, Target, TransportError,
    WriteAuthorization,
};
use rustodin_simulator::{Scenario, SimulatedDevice, partition_table};

const MIB: usize = 1024 * 1024;

fn open(device: &SimulatedDevice) -> Session {
    let mut session = Link::new(Box::new(device.connect())).begin().unwrap();
    session.authorize(&WriteAuthorization::simulated()).unwrap();
    session
}

fn target(file: &str) -> Target {
    Target::from_entry(partition_table().target_for(file).unwrap()).unwrap()
}

fn send(session: &mut Session, file: &str, data: &[u8]) -> Result<(), ProtocolError> {
    session.send_image(
        &target(file),
        &mut &data[..],
        data.len() as u64,
        &mut |_| {},
    )
}

#[test]
fn only_an_unlocked_device_takes_an_unsigned_recovery() {
    let mut image = vec![0u8; 3 * MIB];
    image[..8].copy_from_slice(b"ANDROID!");
    let locked = SimulatedDevice::new(Scenario::Success);
    let answer = send(&mut open(&locked), "recovery.img", &image);
    assert!(
        matches!(
            answer,
            Err(ProtocolError::Refused {
                failure: DeviceFailure(-5),
                ..
            })
        ),
        "{answer:?}"
    );
    assert!(locked.written().is_empty());
    let unlocked = SimulatedDevice::new(Scenario::UnlockedBootloader);
    send(&mut open(&unlocked), "recovery.img", &image).unwrap();
    assert!(unlocked.written()["RECOVERY"].complete);
}

#[test]
fn images_arrive_byte_for_byte() {
    // Sizes around every boundary: one byte, one part, one sequence.
    for device in [
        SimulatedDevice::new(Scenario::Success),
        SimulatedDevice::new(Scenario::Success).legacy(),
    ] {
        let device = device.keep_data();
        let mut session = open(&device);
        for len in [1, MIB - 1, MIB, MIB + 1, 30 * MIB, 30 * MIB + 1, 101 * MIB] {
            let data: Vec<u8> = (0..len).map(|i| ((i * 31) >> 3) as u8).collect();
            let mut last = 0;
            session
                .send_image(
                    &target("super.img"),
                    &mut &data[..],
                    len as u64,
                    &mut |done| {
                        assert!(done > last, "progress must grow");
                        last = done;
                    },
                )
                .unwrap();
            assert_eq!(last, len as u64);
            let written = device.written()["SUPER"].clone();
            assert!(written.complete);
            assert_eq!(written.len, len as u64);
            assert!(written.data == data, "{len} bytes were altered");
        }
        session.finish(After::Reboot).unwrap();
        assert!(device.rebooted());
        assert_eq!(device.violations(), Vec::<String>::new());
    }
}

#[test]
fn the_modem_uses_its_own_packet() {
    let device = SimulatedDevice::new(Scenario::Success).keep_data();
    let mut session = open(&device);
    send(&mut session, "modem.bin.lz4", &[9; 5000]).unwrap();
    assert_eq!(device.written()["RADIO"].data, [9; 5000]);
}

#[test]
fn the_partition_table_survives_the_trip() {
    let device = SimulatedDevice::new(Scenario::Success);
    let mut session = Link::new(Box::new(device.connect())).begin().unwrap();
    let (pit, raw) = session.read_pit().unwrap();
    assert_eq!(pit, partition_table());
    assert_eq!(raw.len(), 16 * 1024);
    // The session is still usable afterwards.
    session.read_pit().unwrap();
    session.finish(After::Stay).unwrap();
    assert!(!device.rebooted());
}

#[test]
fn nothing_is_written_without_authorization() {
    let device = SimulatedDevice::new(Scenario::Success);
    let mut session = Link::new(Box::new(device.connect())).begin().unwrap();
    assert_eq!(
        send(&mut session, "boot.img", &[1; 100]),
        Err(ProtocolError::WritesLocked)
    );
    assert_eq!(
        session.announce_total(100),
        Err(ProtocolError::WritesLocked)
    );
    assert_eq!(device.image_bytes(), 0);
}

#[test]
fn an_authorization_for_the_other_kind_is_refused() {
    let device = SimulatedDevice::new(Scenario::Success);
    let mut session = Link::new(Box::new(device.connect())).begin().unwrap();
    let consent = HardwareConsent {
        experimental_enabled: true,
        analysis_allows: true,
        user_confirmed: true,
    };
    let hardware = WriteAuthorization::hardware(consent).unwrap();
    assert_eq!(
        session.authorize(&hardware),
        Err(ProtocolError::WritesLocked)
    );
}

#[test]
fn failures_are_reported_as_they_happened() {
    let cases = [
        (
            Scenario::Disconnect,
            ProtocolError::Transport(TransportError::Disconnected),
        ),
        (
            Scenario::Timeout,
            ProtocolError::Transport(TransportError::Timeout),
        ),
        (
            Scenario::TransferError,
            ProtocolError::Refused {
                command: 0x66,
                failure: DeviceFailure(-4),
            },
        ),
        (
            Scenario::VerificationFailure,
            ProtocolError::Refused {
                command: 0x66,
                failure: DeviceFailure(-5),
            },
        ),
    ];
    for (scenario, expected) in cases {
        let device = SimulatedDevice::new(scenario).fail_after(2 * MIB as u64);
        let mut session = open(&device);
        assert_eq!(
            send(&mut session, "super.img", &vec![5; 8 * MIB]),
            Err(expected),
            "{scenario:?}"
        );
        assert!(device.written().values().all(|w| !w.complete));
        assert_eq!(device.violations(), Vec::<String>::new());
    }
}

#[test]
fn a_source_that_ends_early_stops_the_transfer() {
    let device = SimulatedDevice::new(Scenario::Success);
    let mut session = open(&device);
    let result = session.send_image(&target("boot.img"), &mut &[0u8; 10][..], 20, &mut |_| {});
    assert!(matches!(result, Err(ProtocolError::Source(_))));
    assert_eq!(
        send(
            &mut open(&SimulatedDevice::new(Scenario::Success)),
            "boot.img",
            &[]
        ),
        Err(ProtocolError::EmptyImage)
    );
}

#[test]
fn one_handshake_per_visit_to_download_mode() {
    let device = SimulatedDevice::new(Scenario::Success);
    open(&device).finish(After::Stay).unwrap();
    let again = Link::new(Box::new(device.connect())).begin();
    assert_eq!(
        again.unwrap_err(),
        ProtocolError::Transport(TransportError::Timeout)
    );
}

#[test]
fn the_device_can_describe_itself_before_the_session() {
    let device = SimulatedDevice::new(Scenario::Success);
    let mut link = Link::new(Box::new(device.connect()));
    assert_eq!(
        link.device_info().unwrap().get("MODEL"),
        Some(rustodin_simulator::MODEL)
    );
    link.begin().unwrap();
}
