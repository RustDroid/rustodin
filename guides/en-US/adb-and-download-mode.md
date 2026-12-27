# ADB and Download Mode are different

ADB talks to Android while it is running. Download Mode talks to the bootloader when Android is not running. A device is never in both at once.

| | ADB | Download Mode |
|---|---|---|
| Android running | Yes | No |
| Needs USB debugging | Yes | No |
| Needs approval on the screen | Yes | Yes, with Volume Up |
| What Rustodin does with it | Reads information and restarts the device | Reads the partition table and writes firmware |

## Why Rustodin uses both

In Download Mode the device says very little about itself. Over ADB it reports the model, the installed version and the bootloader. That is what makes the compatibility analysis reliable.

```mermaid
flowchart LR
  adb["Connect with ADB"] --> read["Rustodin learns the model"]
  read --> dl["Restart into Download Mode"]
  dl --> check["Analysis uses both"]
```

1. Turn on [USB debugging](usb-debugging.md) and connect the device.
2. Wait for the device information to appear.
3. Use **Device > Restart into Download Mode**.

Rustodin keeps what it learned and marks it as remembered, because it cannot prove that the same device came back.
