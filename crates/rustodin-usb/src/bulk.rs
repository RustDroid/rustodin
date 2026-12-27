//! Direct access to the bulk endpoints, on every system where the driver
//! allows it.

use std::fmt;
use std::time::Duration;

use nusb::descriptors::TransferType;
use nusb::transfer::{Buffer, Bulk, Direction, In, Out, TransferError};
use nusb::{Endpoint, MaybeFuture};
use rustodin_protocol::{Transport, TransportError, TransportKind};

use crate::{UsbDevice, UsbError, detect};

const CDC_DATA: u8 = 0x0A;

pub(crate) struct BulkTransport {
    output: Endpoint<Bulk, Out>,
    input: Endpoint<Bulk, In>,
}

impl fmt::Debug for BulkTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BulkTransport")
    }
}

struct Layout {
    interface: u8,
    alternate: u8,
    output: u8,
    input: u8,
}

impl BulkTransport {
    pub fn open(device: &UsbDevice) -> Result<Self, UsbError> {
        let handle = detect::find(device)?.open().wait()?;
        let layout = find_layout(&handle)?;
        // Linux binds these interfaces to the serial driver, which has to let go.
        let interface = handle.detach_and_claim_interface(layout.interface).wait()?;
        if layout.alternate != 0 {
            interface.set_alt_setting(layout.alternate).wait()?;
        }
        Ok(Self {
            output: interface.endpoint::<Bulk, Out>(layout.output)?,
            input: interface.endpoint::<Bulk, In>(layout.input)?,
        })
    }
}

/// Finds the CDC data interface with one bulk endpoint in each direction.
fn find_layout(device: &nusb::Device) -> Result<Layout, UsbError> {
    let configuration = device
        .active_configuration()
        .map_err(|e| UsbError::Other(e.to_string()))?;
    for setting in configuration.interface_alt_settings() {
        if setting.class() != CDC_DATA {
            continue;
        }
        let bulk = |direction| {
            setting
                .endpoints()
                .find(|e| e.transfer_type() == TransferType::Bulk && e.direction() == direction)
                .map(|e| e.address())
        };
        if let (Some(output), Some(input)) = (bulk(Direction::Out), bulk(Direction::In)) {
            return Ok(Layout {
                interface: setting.interface_number(),
                alternate: setting.alternate_setting(),
                output,
                input,
            });
        }
    }
    Err(UsbError::NoInterface)
}

impl Transport for BulkTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::Hardware
    }

    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), TransportError> {
        let completion = self
            .output
            .transfer_blocking(Buffer::from(data.to_vec()), timeout);
        completion.status.map_err(convert)?;
        if completion.actual_len == data.len() {
            Ok(())
        } else {
            // Continuing would shift every following byte.
            Err(TransportError::Io(format!(
                "sent {} of {} bytes",
                completion.actual_len,
                data.len()
            )))
        }
    }

    fn write_empty(&mut self, timeout: Duration) -> Result<(), TransportError> {
        self.output
            .transfer_blocking(Buffer::new(0), timeout)
            .status
            .map_err(convert)
    }

    fn read(&mut self, max: usize, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        // The host controller needs whole packets. A device that sends more
        // than was asked for is out of step, which is reported, not hidden.
        let len = max.max(1).next_multiple_of(self.input.max_packet_size());
        let completion = self.input.transfer_blocking(Buffer::new(len), timeout);
        completion.status.map_err(convert)?;
        let received = completion.buffer.into_vec();
        if received.len() > max {
            return Err(TransportError::Io(format!(
                "received {} bytes instead of {max}",
                received.len()
            )));
        }
        Ok(received)
    }
}

fn convert(error: TransferError) -> TransportError {
    match error {
        TransferError::Cancelled => TransportError::Timeout,
        TransferError::Disconnected => TransportError::Disconnected,
        other => TransportError::Io(other.to_string()),
    }
}
