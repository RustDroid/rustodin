# Device not detected

ID:COM stays grey when the computer does not see a Samsung device. The cause is usually the cable, the port or the driver.

```mermaid
flowchart TD
  a["Does the phone charge?"] -->|no| b["Change the cable or the port"]
  a -->|yes| c["Does the computer see a USB device?"]
  c -->|no| d["The cable may only charge"]
  c -->|yes| e["Check the driver or the permission"]
```

1. Try another cable, one you know transfers data.
2. Connect it to another port, without a hub.
3. Check the mode: the screen must show Download Mode, or Android with the screen unlocked.
4. Close other programs that use the device.
5. Restart the computer and the device.

## Rustodin says the device is of another brand

It works only with Samsung Galaxy devices and sends nothing to the others. If yours is a Samsung, another phone is connected at the same time, or the device is not genuine.

## By system

- **Windows:** install the official driver. See [driver problems](driver.md).
- **Linux:** install the udev rule and reconnect the cable.
- **macOS:** look for the device in System Information > USB.

The **Device** page has a connection check that shows what the computer sees at that moment.
