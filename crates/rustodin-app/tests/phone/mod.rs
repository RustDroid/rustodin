//! A stand-in for the ADB server and for the phone behind it. The tests of the
//! window use it too.

#![allow(dead_code)]

use std::fs::File;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use rustodin_adb::Client;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub(crate) const SERIAL: &str = "R5CT1234XYZ";

/// The device behind the server.
#[derive(Debug, Clone, Default)]
pub(crate) struct Phone {
    pub(crate) state: &'static str,
    /// Knows the command of TWRP and not the request of Android. Like
    /// `OrangeFox`, it does not have the property of TWRP.
    pub(crate) twrp: bool,
    /// Refuses to go straight to the sideload, as Android 9 does.
    pub(crate) by_hand: bool,
    /// Leaves in the middle of the package.
    pub(crate) vanishes: bool,
    /// The recovery has no shell.
    pub(crate) stock: bool,
    /// What the recovery writes to its log during the installation.
    pub(crate) says: &'static str,
    pub(crate) log: String,
    pub(crate) received: Vec<u8>,
    pub(crate) requests: Vec<String>,
}

pub(crate) type Shared = Arc<Mutex<Phone>>;

pub(crate) fn lock(phone: &Shared) -> MutexGuard<'_, Phone> {
    phone.lock().unwrap()
}

pub(crate) fn connect(phone: Phone) -> (Client, Shared) {
    let (address, phone) = listen(phone);
    (Client::at(address), phone)
}

pub(crate) fn listen(phone: Phone) -> (SocketAddr, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let phone = Arc::new(Mutex::new(phone));
    let shared = Arc::clone(&phone);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let phone = Arc::clone(&shared);
            thread::spawn(move || serve(stream, &phone));
        }
    });
    (address, phone)
}

fn serve(mut stream: TcpStream, phone: &Shared) {
    while let Some(request) = read_request(&mut stream) {
        if request.starts_with("host:transport:") {
            stream.write_all(b"OKAY").unwrap();
            continue;
        }
        lock(phone).requests.push(request.clone());
        if request == "host:devices-l" {
            let state = lock(phone).state;
            let text = format!(
                "{SERIAL}   {state} usb:1-4 product:r8qxx model:SM_G780G device:r8q transport_id:1\n"
            );
            write!(stream, "OKAY{:04x}{text}", text.len()).unwrap();
            return;
        }
        let _ = answer(&mut stream, &request, phone);
        return;
    }
}

fn answer(stream: &mut TcpStream, request: &str, phone: &Shared) -> std::io::Result<()> {
    let now = lock(phone).clone();
    if let Some(command) = request.strip_prefix("shell:") {
        if now.state == "sideload" || now.stock {
            return stream.write_all(b"FAIL0006closed");
        }
        stream.write_all(b"OKAY")?;
        return match command {
            "getprop" => {
                stream.write_all(b"[ro.product.device]: [r8q]\n[ro.serialno]: [R5CT1234XYZ]\n")
            }
            "getprop ro.twrp.version; command -v twrp" => {
                let found: &[u8] = if now.twrp {
                    b"\n/system/bin/twrp\n"
                } else {
                    b"\n"
                };
                stream.write_all(found)
            }
            "twrp sideload" => {
                lock(phone).state = "sideload";
                Ok(())
            }
            "cat /tmp/recovery.log 2>/dev/null" => stream.write_all(now.log.as_bytes()),
            _ => Ok(()),
        };
    }
    if let Some(target) = request.strip_prefix("reboot:") {
        stream.write_all(b"OKAY")?;
        if target == "sideload" && now.by_hand {
            return stream.write_all(b"'adb root' is required for 'adb reboot sideload'.\n");
        }
        lock(phone).state = match target {
            "sideload" if !now.twrp => "sideload",
            // The user picks the option on the screen a moment later.
            "recovery" if !now.twrp => "sideload",
            _ => "recovery",
        };
        return Ok(());
    }
    let Some(sizes) = request.strip_prefix("sideload-host:") else {
        return stream.write_all(b"FAIL0006closed");
    };
    let (len, block) = sizes.split_once(':').unwrap();
    let (len, block): (usize, usize) = (len.parse().unwrap(), block.parse().unwrap());
    stream.write_all(b"OKAY")?;
    let count = len.div_ceil(block);
    let mut data = vec![0u8; len];
    // The table of contents at the end comes first, then everything, twice.
    for index in std::iter::once(count - 1).chain((0..count).chain(0..count)) {
        if now.vanishes && index == count / 2 {
            lock(phone).state = "offline";
            return Ok(());
        }
        write!(stream, "{index:08}")?;
        let start = index * block;
        let end = len.min(start + block);
        stream.read_exact(&mut data[start..end])?;
    }
    // Longer than one read of the computer takes.
    thread::sleep(Duration::from_millis(600));
    let mut phone = lock(phone);
    phone.received = data;
    phone.log.push_str(now.says);
    phone.state = "recovery";
    drop(phone);
    stream.write_all(b"DONEDONE")
}

fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len).ok()?, 16).ok()?;
    let mut text = vec![0u8; len];
    stream.read_exact(&mut text).ok()?;
    String::from_utf8(text).ok()
}

/// A package of a few blocks and a bit, for `device`.
pub(crate) fn package(dir: &Path, device: &str) -> PathBuf {
    let path = dir.join("update.zip");
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in [
        (
            "META-INF/com/google/android/update-binary",
            vec![7; 300_001],
        ),
        (
            "META-INF/com/android/metadata",
            format!("pre-device={device}\n").into_bytes(),
        ),
    ] {
        zip.start_file(name, stored).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap();
    path
}
