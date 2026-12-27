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
            "host:devices" => ("R5CT1234XYZ\tdevice\nemulator-5554\tunauthorized\n", true),
            "host:transport:R5CT1234XYZ" => {
                stream.write_all(b"OKAY").unwrap();
                continue;
            }
            "shell:getprop" => ("[ro.product.model]: [SM-S918B]\n", false),
            "shell:dumpsys battery" => ("  level: 55\n", false),
            "reboot:download" => ("", false),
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

fn device(serial: &str, state: AdbState) -> AdbDevice {
    AdbDevice {
        serial: serial.into(),
        state,
    }
}

#[test]
fn lists_and_identifies() {
    let (client, _) = server();
    assert_eq!(client.version().unwrap(), 41);
    let devices = client.devices().unwrap();
    assert_eq!(
        devices,
        [
            device("R5CT1234XYZ", AdbState::Device),
            device("emulator-5554", AdbState::Unauthorized),
        ]
    );
    let profile = client.identify(&devices[0]).unwrap();
    assert_eq!(profile.mode, ConnectionMode::AndroidAdb);
    assert_eq!(profile.text(DeviceFact::Model), Some("SM-S918B"));
    assert_eq!(profile.battery_percent(), Some(55));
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
