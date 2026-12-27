# Bootloader incompatible and downgrades

The firmware has a lower bootloader revision than the device. The device would refuse it, so Rustodin blocks it before it starts.

This protection exists to stop someone from installing an old version with known security flaws. The counter is stored in the hardware and does not go down.

| Installed | Firmware | Result |
|---|---|---|
| 3 | 3 | Accepted |
| 3 | 4 | Accepted, and the device goes to 4 |
| 4 | 3 | Refused |

## What you can do

1. Find a firmware with the same or a higher [revision](bootloader-revision.md).
2. Going back to an older Android is possible only when that version has the same revision.
3. Downgrades normally require erasing all data.

> [!CAUTION]
> Do not try to write only AP to avoid the check. Mixing an old system with a new bootloader is a common cause of a device that does not start.
