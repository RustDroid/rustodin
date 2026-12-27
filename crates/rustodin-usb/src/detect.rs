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

/// Lists the connected Samsung devices without opening any of them.
pub fn list() -> Result<Vec<UsbDevice>, UsbError> {
    Ok(nusb::list_devices()
        .wait()?
        .filter(|info| info.vendor_id() == SAMSUNG)
        .filter(|info| is_phone(info.product_id(), info.class()))
        .map(|info| UsbDevice::from_info(&info))
        .collect())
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
        if let Ok(devices) = list() {
            assert!(devices.iter().all(|d| d.vendor == SAMSUNG));
        }
    }
}
