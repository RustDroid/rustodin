//! Finding out what is connected.

use rustodin_adb::{AdbDevice, AdbError, Client};
use rustodin_core::{Confidence, ConnectionMode, DeviceFact, DeviceProfile, Source};
use rustodin_diagnostics::ErrorCode;
use rustodin_usb::{OtherPhone, UsbDevice, UsbError, UsbMode};

/// Result of looking at the USB bus and at the ADB server once.
#[derive(Debug, Default)]
pub struct Found {
    pub usb: Vec<UsbDevice>,
    /// Phones that Samsung did not make.
    pub others: Vec<OtherPhone>,
    pub adb: Vec<AdbDevice>,
    /// Whether the ADB server was asked at all.
    pub asked_adb: bool,
    pub usb_error: Option<UsbError>,
    pub adb_error: Option<AdbError>,
}

/// Looks without opening any device. Safe to call at any time.
#[must_use]
pub fn scan_devices(adb: &Client) -> Found {
    let mut found = scan_usb();
    found.asked_adb = true;
    match adb.devices() {
        Ok(devices) => found.adb = devices,
        Err(error) => found.adb_error = Some(error),
    }
    found
}

/// Looks only at the USB bus.
#[must_use]
pub fn scan_usb() -> Found {
    let mut found = Found::default();
    match rustodin_usb::list() {
        Ok(bus) => {
            found.usb = bus.samsung;
            found.others = bus.others;
        }
        Err(error) => found.usb_error = Some(error),
    }
    found
}

/// The connection worth showing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Presence {
    Nothing,
    Download(UsbDevice),
    /// Several devices are in Download Mode and none may be picked for the user.
    Several(usize),
    Adb(AdbDevice, Option<UsbDevice>),
    /// A Samsung device that this computer does not reach through ADB.
    Usb(UsbDevice),
}

impl Found {
    pub(crate) fn presence(&self) -> Presence {
        let download: Vec<&UsbDevice> = self
            .usb
            .iter()
            .filter(|d| d.mode == UsbMode::Download)
            .collect();
        match download.as_slice() {
            [] => {}
            [one] => return Presence::Download((*one).clone()),
            many => return Presence::Several(many.len()),
        }
        // The ADB server also lists emulators and other brands, so a device
        // counts only if USB shows a Samsung with the same serial number.
        for usb in &self.usb {
            if let Some(adb) = self
                .adb
                .iter()
                .find(|a| usb.serial.as_deref() == Some(a.serial.as_str()))
            {
                return Presence::Adb(adb.clone(), Some(usb.clone()));
            }
        }
        // A device may hide its serial number, or not say who made it. What it
        // calls itself still tells that it is a Samsung.
        if let Some(adb) = self.adb.iter().find(|a| by_cable(a) && a.is_samsung()) {
            return Presence::Adb(adb.clone(), None);
        }
        let offers_adb = |usb: &&UsbDevice| usb.adb == Some(true);
        match self.usb.iter().find(offers_adb).or(self.usb.first()) {
            Some(usb) => Presence::Usb(usb.clone()),
            None => Presence::Nothing,
        }
    }
}

/// The serial number of a device on the network is an address.
fn by_cable(adb: &AdbDevice) -> bool {
    !adb.serial.contains(':') && !adb.serial.starts_with("adb-")
}

impl Presence {
    /// Keeps what the last look at the same connection said, if the system did
    /// not tell the interfaces this time.
    pub(crate) fn complete(&mut self, before: &Self) {
        const fn usb(presence: &Presence) -> Option<&UsbDevice> {
            match presence {
                Presence::Usb(usb) | Presence::Adb(_, Some(usb)) => Some(usb),
                _ => None,
            }
        }
        let known = usb(before).map(|usb| (usb.location(), usb.adb));
        if let Self::Usb(usb) | Self::Adb(_, Some(usb)) = self
            && usb.adb.is_none()
            && let Some((location, adb)) = known
            && location == usb.location()
        {
            usb.adb = adb;
        }
    }

    /// Whether the device offers ADB and no ADB server shows it.
    pub(crate) fn waits_for_adb(&self) -> bool {
        matches!(self, Self::Usb(usb) if usb.adb == Some(true))
    }

    pub(crate) fn port(&self) -> Option<String> {
        match self {
            Self::Adb(_, None) => Some("ADB".to_owned()),
            Self::Download(usb) | Self::Usb(usb) | Self::Adb(_, Some(usb)) => Some(usb.location()),
            _ => None,
        }
    }

    /// What USB alone reveals.
    pub(crate) fn basic_profile(&self) -> Option<DeviceProfile> {
        let (mode, usb) = match self {
            Self::Nothing | Self::Several(_) => return None,
            Self::Download(usb) => (ConnectionMode::Download, Some(usb)),
            Self::Usb(usb) if self.waits_for_adb() => (ConnectionMode::AdbWaiting, Some(usb)),
            Self::Usb(usb) => (ConnectionMode::AndroidUsb, Some(usb)),
            Self::Adb(adb, usb) => (adb.state.mode(), usb.as_ref()),
        };
        let mut profile = DeviceProfile::new(mode);
        profile.set(
            DeviceFact::Manufacturer,
            "Samsung",
            Source::Usb,
            Confidence::High,
        );
        if let Some(speed) = usb.and_then(|u| u.speed) {
            profile.set(
                DeviceFact::UsbSpeed,
                speed.label(),
                Source::Usb,
                Confidence::High,
            );
        }
        Some(profile)
    }

    pub(crate) const fn problem(&self) -> Option<ErrorCode> {
        match self {
            Self::Several(_) => Some(ErrorCode::UsbMultiple),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustodin_adb::AdbState;

    fn usb(product: u16, serial: &str) -> UsbDevice {
        let mode = if product == 0x685D {
            UsbMode::Download
        } else {
            UsbMode::Running
        };
        UsbDevice {
            vendor: 0x04E8,
            product,
            mode,
            bus: "3".into(),
            address: 7,
            speed: None,
            adb: None,
            name: None,
            serial: (!serial.is_empty()).then(|| serial.to_owned()),
        }
    }

    fn adb(serial: &str) -> AdbDevice {
        AdbDevice::new(serial, AdbState::Device)
    }

    #[test]
    fn download_mode_comes_first_and_is_never_guessed() {
        let mut found = Found {
            usb: vec![usb(0x6860, "A"), usb(0x685D, "")],
            ..Found::default()
        };
        assert!(matches!(found.presence(), Presence::Download(_)));
        found.usb.push(usb(0x685D, ""));
        assert_eq!(found.presence(), Presence::Several(2));
        assert_eq!(found.presence().problem(), Some(ErrorCode::UsbMultiple));
    }

    #[test]
    fn a_custom_recovery_is_recognized_by_its_names() {
        let recovery = AdbDevice {
            model: Some("twrp_r8q".into()),
            codename: Some("r8q".into()),
            ..AdbDevice::new("A", AdbState::Recovery)
        };
        let mut found = Found {
            adb: vec![adb("emulator-5554"), recovery],
            ..Found::default()
        };
        assert!(matches!(found.presence(), Presence::Adb(d, None) if d.serial == "A"));
        // A phone on the network is not the one on the cable.
        found.adb[1].serial = "192.168.0.9:5555".into();
        assert_eq!(found.presence(), Presence::Nothing);
    }

    #[test]
    fn a_device_that_offers_adb_waits_for_it() {
        let offers = |adb| UsbDevice {
            adb,
            ..usb(0x6860, "A")
        };
        let presence = |adb| Presence::Usb(offers(adb));
        let mode = |p: &Presence| p.basic_profile().unwrap().mode;
        assert_eq!(mode(&presence(Some(true))), ConnectionMode::AdbWaiting);
        assert_eq!(mode(&presence(Some(false))), ConnectionMode::AndroidUsb);
        // Windows may fail to tell. That is not a change.
        let mut unsure = presence(None);
        unsure.complete(&presence(Some(true)));
        assert_eq!(unsure, presence(Some(true)));
        let mut elsewhere = Presence::Usb(UsbDevice {
            address: 9,
            ..offers(None)
        });
        elsewhere.complete(&presence(Some(true)));
        assert!(!elsewhere.waits_for_adb());
        // Of two devices, the one that can be reached is worth showing.
        let found = Found {
            usb: vec![usb(0x6860, "B"), offers(Some(true))],
            ..Found::default()
        };
        assert!(found.presence().waits_for_adb());
    }

    #[test]
    fn other_brands_and_emulators_are_ignored() {
        let found = Found {
            adb: vec![adb("emulator-5554")],
            ..Found::default()
        };
        assert_eq!(found.presence(), Presence::Nothing);
        let found = Found {
            usb: vec![usb(0x6860, "A")],
            adb: vec![adb("B")],
            ..Found::default()
        };
        assert!(matches!(found.presence(), Presence::Usb(_)));
        let found = Found {
            usb: vec![usb(0x6860, "A")],
            adb: vec![adb("B"), adb("A")],
            ..Found::default()
        };
        assert!(matches!(found.presence(), Presence::Adb(d, _) if d.serial == "A"));
    }
}
