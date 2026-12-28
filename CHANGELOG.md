# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Fixed

- The technical log and the error messages no longer have a part of the unique identifier of the device.
- A partition table given on its own is used even when the firmware has another inside.
- The command line says when a CSC was left out because of HOME_CSC.
- A folder inside the firmware folder that cannot be read is reported, not skipped, and every file that fails is named, not only the first.

## [0.1.0-alpha.4] - 2026-12-28

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. No flash was validated on a physical device.

### Added

- Rustodin reads which device a file was made for: the codename inside recovery and vbmeta images, official firmware and packages for the sideload. A file that names another device is not loaded. An `r8q` recovery on an `r9q` device is one example.
- When only the name of the file is about another device, Rustodin asks before it is loaded.
- The Flash page shows which device each file was made for.
- Loose recovery and vbmeta images are recognized by their contents, whatever their name is.
- Animations with the springs of Material 3 Expressive in the pages, dialogs, buttons, switches and colors, and in the welcome.
- Motion blur when the page changes. It has its own switch in Settings, and so do all the animations.

### Fixed

- The command line no longer flashes the remaining files when one cannot be read or would be left out.
- The handshake no longer fails when the answer about the model arrives late.
- A firmware is no longer blocked because the partition table gives the same file name to a partition and to its backup, as on the Galaxy A01.

## [0.1.0-alpha.3] - 2026-12-28

Test version, published for Windows x86-64 and Arch Linux x86-64. Nothing was tested on a physical device.

### Added

- ADB Sideload: choose the package, confirm once, and Rustodin restarts the device, sends the package and copies the installation logs. It is off in Download Mode. Also in the command line, as `sideload` and `reboot sideload`.
- The model appears in Download Mode when the device answers. Rustodin asks once, before anything else, and a setting turns it off.
- Devices are recognized by codename, such as `r8q` or `a72q`, and it can be typed in place of the model.
- Welcome and short tutorial, the first time or from Settings.
- Six colors for the window.
- Package for Arch Linux.
- A device with version 4 or newer of the Download Mode protocol is only read. A flash stops before anything is written, because the authentication it asks for is not documented.
- Guide to ADB Sideload.

### Changed

- New window, in the way of Material 3 Expressive.
- The simulator is off until it is turned on in Settings.
- The udev rule also gives access to ADB in the recovery.

### Fixed

- On Linux, the udev rule stopped working right after the device was connected, so ModemManager could talk to it.
- The progress of the preparation no longer shows for a moment when a flash begins.

## [0.1.0-alpha.2] - 2026-12-27

### Added

- The computer no longer falls asleep by itself during a flash.
- The comparison and the compatibility report can be saved on their own, from the window and with `analyze --save-comparison` and `--save-report`.
- Guide to test a device by reading only.
- Tests of the USB layer against a device that the Linux kernel sees as connected.

### Changed

- The license is now MIT or Apache-2.0.

## [0.1.0-alpha.1] - 2026-12-27

First test version, published for Windows x86-64. Nothing was tested on a physical device.

### Added

- Desktop application and command line over the same engine, in English and Brazilian Portuguese.
- Identification of BL, AP, CP, CSC, HOME_CSC and USERDATA packages by their contents. TAR, TAR.MD5, ZIP, LZ4, sparse and boot images.
- Compatibility analysis with four verdicts and a reason for each check.
- Dry run that goes through the whole process without writing.
- Download Mode protocol: handshake, session, partition table and image transfer.
- Simulated device with eight scenarios, including an unlocked bootloader, disconnection, timeout and write failures.
- Experimental flashing of physical devices, off by default.
- Device information and restart through ADB.
- Error catalog with causes and solutions, structured log, and support report without personal data.
- Firmware library, comparison, contents viewer, checksum tool and history.
- 36 offline guides in each language.
- Packages for Windows, Linux and macOS, on x86-64 and ARM64.
- List of 3,275 Samsung models, with search by name, and a notice when the connected phone is of another brand.
- Download of ADB from Google on request, with a fixed version and SHA-256.
- One Restart button for Recovery, Download Mode and Android.
- Way to accept the risk of an official firmware that was not recognized as being for the device. Damaged files and older bootloaders stay blocked.
- Warning before a custom recovery or vbmeta image, which can be hidden.
- Menu entry for the AppImage, which also gives the window its icon on Wayland.

### Changed

- Windows draws with DirectX 12 and falls back to OpenGL. Before, Rustodin did not open without an OpenGL 2.0 driver.
- The search for devices has its own thread, so a click never waits for it.
- The library draws only the files in view.
- On Windows, the first window fits small screens, with the Start button in view.
