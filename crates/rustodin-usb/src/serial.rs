//! Download Mode through the COM port created by Samsung's Windows driver.
//!
//! Experimental: a serial port has no way to send a zero-length packet, which
//! some bootloaders are reported to expect.

use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

use rustodin_protocol::{Transport, TransportError, TransportKind};
use serialport::{SerialPort, SerialPortType};

use crate::{UsbDevice, UsbError};

pub(crate) struct SerialTransport {
    port: Box<dyn SerialPort>,
}

impl std::fmt::Debug for SerialTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerialTransport")
            .field("port", &self.port.name())
            .finish()
    }
}

impl SerialTransport {
    pub fn open(device: &UsbDevice) -> Result<Self, UsbError> {
        let ports = serialport::available_ports().map_err(|e| UsbError::Other(e.to_string()))?;
        let matching: Vec<_> = ports
            .into_iter()
            .filter(|port| {
                matches!(&port.port_type, SerialPortType::UsbPort(usb)
                    if usb.vid == device.vendor && usb.pid == device.product)
            })
            .collect();
        let [port] = matching.as_slice() else {
            return Err(UsbError::Driver(format!(
                "{} matching serial ports",
                matching.len()
            )));
        };
        // The speed is ignored by a USB port but has to be given.
        let port = serialport::new(&port.port_name, 115_200)
            .timeout(Duration::from_secs(1))
            .open()
            .map_err(|e| match e.kind {
                serialport::ErrorKind::NoDevice => UsbError::Busy(e.to_string()),
                serialport::ErrorKind::Io(ErrorKind::PermissionDenied) => {
                    UsbError::Busy(e.to_string())
                }
                _ => UsbError::Other(e.to_string()),
            })?;
        Ok(Self { port })
    }

    fn set_timeout(&mut self, timeout: Duration) -> Result<(), TransportError> {
        self.port
            .set_timeout(timeout)
            .map_err(|e| TransportError::Io(e.to_string()))
    }
}

impl Transport for SerialTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::Hardware
    }

    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), TransportError> {
        self.set_timeout(timeout)?;
        self.port
            .write_all(data)
            .and_then(|()| self.port.flush())
            .map_err(|e| convert(&e))
    }

    fn write_empty(&mut self, _timeout: Duration) -> Result<(), TransportError> {
        Ok(())
    }

    fn read(&mut self, max: usize, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.set_timeout(timeout)?;
        let mut data = vec![0u8; max];
        let mut filled = self.port.read(&mut data).map_err(|e| convert(&e))?;
        // A serial port may split one transfer into several reads.
        self.set_timeout(Duration::from_millis(50))?;
        while filled < max {
            match self.port.read(&mut data[filled..]) {
                Ok(0) => break,
                Ok(read) => filled += read,
                Err(error) if error.kind() == ErrorKind::TimedOut => break,
                Err(error) => return Err(convert(&error)),
            }
        }
        data.truncate(filled);
        Ok(data)
    }
}

fn convert(error: &std::io::Error) -> TransportError {
    match error.kind() {
        ErrorKind::TimedOut => TransportError::Timeout,
        ErrorKind::NotFound | ErrorKind::BrokenPipe | ErrorKind::NotConnected => {
            TransportError::Disconnected
        }
        ErrorKind::PermissionDenied => TransportError::Disconnected,
        _ => TransportError::Io(error.to_string()),
    }
}
