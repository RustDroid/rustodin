# What firmware is

Firmware is the system software that Samsung installs on the device. It holds Android and One UI, and also the lower layers that start the phone and control the modem.

Rustodin works with official firmware packages. A complete package usually has four files, and each one covers a different part of the device.

```mermaid
flowchart LR
  bl["BL: bootloader"] --> ap["AP: Android and recovery"]
  ap --> cp["CP: modem"]
  cp --> csc["CSC: region and operator"]
```

## Why it is split

- **BL** starts the device and checks everything that comes after it.
- **AP** is the largest file. It has Android, One UI, the kernel and the recovery.
- **CP** makes calls, messages and mobile data work. Devices without a modem do not have it.
- **CSC** adapts the system to a country and an operator.

## What it is not

Firmware is not an app and it is not a backup. Installing it replaces the system. Depending on the files, it also erases everything stored on the device.

Next: [what goes in BL, AP, CP and CSC](firmware-files.md).
