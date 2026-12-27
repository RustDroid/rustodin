use nusb::MaybeFuture;
use serde::Serialize;

use crate::UsbError;

pub const SAMSUNG: u16 = 0x04E8;
/// Product identifiers used by Download Mode. The same three are known to
/// Heimdall and to the public USB ID database.
pub const DOWNLOAD_PRODUCTS: [u16; 3] = [0x6601, 0x685D, 0x68C3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsbMode {
    Download,
    /// Android, Recovery or anything else. USB alone cannot tell them apart.
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsbSpeed {
    Low,
    Full,
    High,
    Super,
    SuperPlus,
}

impl UsbSpeed {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "USB 1.1 (1.5 Mbit/s)",
            Self::Full => "USB 1.1 (12 Mbit/s)",
            Self::High => "USB 2.0 (480 Mbit/s)",
            Self::Super => "USB 3 (5 Gbit/s)",
            Self::SuperPlus => "USB 3 (10 Gbit/s)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsbDevice {
    pub vendor: u16,
    pub product: u16,
    pub mode: UsbMode,
    pub bus: String,
    pub address: u8,
    pub speed: Option<UsbSpeed>,
    pub name: Option<String>,
    /// Never logged or exported. Used only to notice that a device changed.
    #[serde(skip)]
    pub serial: Option<String>,
}

impl UsbDevice {
    /// The text of the ID:COM field, such as `1:[bus 3, 12]`.
    #[must_use]
    pub fn location(&self) -> String {
        format!(
            "{:04X}:{:04X} [{}:{}]",
            self.vendor, self.product, self.bus, self.address
        )
    }

    fn from_info(info: &nusb::DeviceInfo) -> Self {
        let download = DOWNLOAD_PRODUCTS.contains(&info.product_id());
        Self {
            vendor: info.vendor_id(),
            product: info.product_id(),
            mode: if download {
                UsbMode::Download
            } else {
                UsbMode::Running
            },
            bus: info.bus_id().to_owned(),
            address: info.device_address(),
            speed: info.speed().and_then(|speed| {
                Some(match speed {
                    nusb::Speed::Low => UsbSpeed::Low,
                    nusb::Speed::Full => UsbSpeed::Full,
                    nusb::Speed::High => UsbSpeed::High,
                    nusb::Speed::Super => UsbSpeed::Super,
                    nusb::Speed::SuperPlus => UsbSpeed::SuperPlus,
                    _ => return None,
                })
            }),
            name: info.product_string().map(str::to_owned),
            serial: info.serial_number().map(str::to_owned),
        }
    }
}

/// A phone or tablet that Samsung did not make. Rustodin only warns about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OtherPhone {
    pub brand: String,
    pub vendor: u16,
    pub product: u16,
}

/// What is on the USB bus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bus {
    pub samsung: Vec<UsbDevice>,
    pub others: Vec<OtherPhone>,
}

/// Lists the connected phones without opening any of them.
pub fn list() -> Result<Bus, UsbError> {
    let mut bus = Bus::default();
    for info in nusb::list_devices().wait()? {
        if info.vendor_id() == SAMSUNG {
            if is_phone(info.product_id(), info.class()) {
                bus.samsung.push(UsbDevice::from_info(&info));
            }
            continue;
        }
        let interfaces: Vec<[u8; 3]> = info
            .interfaces()
            .map(|i| [i.class(), i.subclass(), i.protocol()])
            .collect();
        if let Some(brand) = other_brand(info.vendor_id(), &interfaces) {
            let brand = brand
                .map(str::to_owned)
                .or_else(|| info.manufacturer_string().map(str::to_owned))
                .unwrap_or_else(|| format!("USB {:04X}", info.vendor_id()));
            bus.others.push(OtherPhone {
                brand,
                vendor: info.vendor_id(),
                product: info.product_id(),
            });
        }
    }
    Ok(bus)
}

/// Phone brands by USB vendor, from the public USB ID database.
const BRANDS: [(u16, &str); 22] = [
    (0x0421, "Nokia"),
    (0x0482, "Kyocera"),
    (0x04DD, "Sharp"),
    (0x05AC, "Apple"),
    (0x0B05, "ASUS"),
    (0x0BB4, "HTC"),
    (0x0FCE, "Sony"),
    (0x1004, "LG"),
    (0x109B, "Hisense"),
    (0x12D1, "Huawei"),
    (0x17EF, "Lenovo"),
    (0x18D1, "Google"),
    (0x19D2, "ZTE"),
    (0x1BBB, "TCL"),
    (0x22B8, "Motorola"),
    (0x22D9, "OPPO"),
    (0x2717, "Xiaomi"),
    (0x2916, "Yota"),
    (0x2A45, "Meizu"),
    (0x2A70, "OnePlus"),
    (0x2AE5, "Fairphone"),
    (0x2E04, "HMD Global"),
];

/// `Some` for a phone, with its brand when the vendor is known.
///
/// Many of these companies also make keyboards and network cards, so the vendor
/// alone says nothing. An ADB or fastboot interface does, and so does a photo
/// transfer interface on a vendor that makes phones. Cameras have one too.
fn other_brand(vendor: u16, interfaces: &[[u8; 3]]) -> Option<Option<&'static str>> {
    const ADB: [u8; 3] = [0xFF, 0x42, 0x01];
    const FASTBOOT: [u8; 3] = [0xFF, 0x42, 0x03];
    const PHOTOS: [u8; 3] = [0x06, 0x01, 0x01];
    let brand = BRANDS
        .iter()
        .find(|(id, _)| *id == vendor)
        .map(|(_, brand)| *brand);
    let phone = interfaces.contains(&ADB)
        || interfaces.contains(&FASTBOOT)
        || (brand.is_some() && interfaces.contains(&PHOTOS));
    phone.then_some(brand)
}

/// Samsung's vendor id also covers printers, disks and hubs.
fn is_phone(product: u16, class: u8) -> bool {
    const HUB: u8 = 0x09;
    class != HUB && (DOWNLOAD_PRODUCTS.contains(&product) || (0x6800..=0x68FF).contains(&product))
}

pub(crate) fn find(device: &UsbDevice) -> Result<nusb::DeviceInfo, UsbError> {
    nusb::list_devices()
        .wait()?
        .find(|info| {
            info.vendor_id() == device.vendor
                && info.product_id() == device.product
                && info.bus_id() == device.bus
                && info.device_address() == device.address
        })
        .ok_or(UsbError::Gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_phones_are_listed() {
        assert!(is_phone(0x685D, 2));
        assert!(is_phone(0x6860, 0));
        assert!(is_phone(0x6601, 2));
        assert!(!is_phone(0x685D, 9), "hub");
        assert!(!is_phone(0x3301, 0), "printer");
        assert!(!is_phone(0x61F5, 0), "portable SSD");
    }

    #[test]
    fn listing_works_without_devices() {
        // Runs on CI machines, where the list is simply empty.
        if let Ok(bus) = list() {
            assert!(bus.samsung.iter().all(|d| d.vendor == SAMSUNG));
            assert!(bus.others.iter().all(|d| d.vendor != SAMSUNG));
        }
    }

    #[test]
    fn phones_of_other_brands_are_told_from_other_hardware() {
        let (photos, adb, keyboard) = ([6, 1, 1], [0xFF, 0x42, 1], [3, 1, 1]);
        assert_eq!(other_brand(0x2717, &[photos]), Some(Some("Xiaomi")));
        assert_eq!(other_brand(0x05AC, &[photos]), Some(Some("Apple")));
        assert_eq!(
            other_brand(0x18D1, &[[0xFF, 0x42, 3]]),
            Some(Some("Google"))
        );
        assert_eq!(other_brand(0xABCD, &[adb]), Some(None), "unknown vendor");
        assert_eq!(other_brand(0x05AC, &[keyboard]), None, "Apple keyboard");
        assert_eq!(other_brand(0x04A9, &[photos]), None, "Canon camera");
        assert_eq!(other_brand(0x0B05, &[]), None);
    }
}
