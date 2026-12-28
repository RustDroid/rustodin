//! Talks to a stand-in for the ADB server over a real socket.

#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use rustodin_adb::{AdbDevice, AdbError, AdbState, Client, RebootTarget};
use rustodin_core::{ConnectionMode, DeviceFact};

type Requests = Arc<Mutex<Vec<String>>>;

fn server() -> (Client, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Client::at(listener.local_addr().unwrap());
    let requests = Requests::default();
    let seen = Arc::clone(&requests);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            serve(stream, &seen);
        }
    });
    (client, requests)
}

fn serve(mut stream: TcpStream, seen: &Requests) {
    while let Some(request) = read_request(&mut stream) {
        seen.lock().unwrap().push(request.clone());
        let (text, framed) = match request.as_str() {
            "host:version" => ("0029", true),
            "host:devices-l" => (
                "R5CT1234XYZ            device usb:1-4 product:dm3qxx model:SM_S918B \
                 device:dm3q transport_id:1\n\
                 emulator-5554          unauthorized transport_id:2\n",
                true,
            ),
            "host:transport:R5CT1234XYZ" => {
                stream.write_all(b"OKAY").unwrap();
                continue;
            }
            "shell:getprop" => ("[ro.product.model]: [SM-S918B]\n", false),
            "shell:dumpsys battery" => ("  level: 55\n", false),
            "reboot:download" => ("", false),
            "reboot:sideload" => ("'adb root' is required for 'adb reboot sideload'.\n", false),
            _ => {
                let reason = "device unauthorized.";
                write!(stream, "FAIL{:04x}{reason}", reason.len()).unwrap();
                return;
            }
        };
        stream.write_all(b"OKAY").unwrap();
        if framed {
            write!(stream, "{:04x}", text.len()).unwrap();
        }
        stream.write_all(text.as_bytes()).unwrap();
        return;
    }
}

fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len).ok()?, 16).ok()?;
    let mut text = vec![0u8; len];
    stream.read_exact(&mut text).ok()?;
    String::from_utf8(text).ok()
}

#[test]
fn lists_and_identifies() {
    let (client, _) = server();
    assert_eq!(client.version().unwrap(), 41);
    let devices = client.devices().unwrap();
    assert_eq!(
        devices,
        [
            AdbDevice {
                model: Some("SM_S918B".into()),
                codename: Some("dm3q".into()),
                ..AdbDevice::new("R5CT1234XYZ", AdbState::Device)
            },
            AdbDevice::new("emulator-5554", AdbState::Unauthorized),
        ]
    );
    let profile = client.identify(&devices[0]).unwrap();
    assert_eq!(profile.mode, ConnectionMode::AndroidAdb);
    assert_eq!(profile.text(DeviceFact::Model), Some("SM-S918B"));
    assert_eq!(profile.battery_percent(), Some(55));
    // Only the list has it.
    assert_eq!(profile.text(DeviceFact::Codename), Some("dm3q"));
    assert!(matches!(
        client.identify(&devices[1]),
        Err(AdbError::Unauthorized)
    ));
}

#[test]
fn restarts_through_the_official_service() {
    let (client, requests) = server();
    client
        .reboot("R5CT1234XYZ", RebootTarget::Download)
        .unwrap();
    assert_eq!(
        *requests.lock().unwrap(),
        ["host:transport:R5CT1234XYZ", "reboot:download"]
    );
    // Android 9 and older refuse with a sentence after the OKAY.
    assert!(matches!(
        client.reboot("R5CT1234XYZ", RebootTarget::Sideload),
        Err(AdbError::Refused(why)) if why.contains("root")
    ));
    assert!(matches!(
        client.reboot("other", RebootTarget::System),
        Err(AdbError::Unauthorized)
    ));
}

#[test]
fn a_missing_server_is_explained() {
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert!(matches!(
        Client::at(address).devices(),
        Err(AdbError::NoServer(_))
    ));
}
