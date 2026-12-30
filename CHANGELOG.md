# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

## [0.1.0-alpha.9] - 2026-12-30

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. A flash worked on two physical devices, with earlier builds: an `SM-A015M` with the command line on Linux, and an `SM-G781B` with the window on Windows. The changes in the sideload were tried with an emulated device only.

### Added

- When a Samsung with USB debugging, or in a recovery, is connected and no ADB server is running, Rustodin starts the one this computer has. Without ADB, the Sideload and Device pages say so and have the button to download it.
- The error `ADB-010`, for a device that offers ADB on the USB bus and that the ADB server does not list. Before, a sideload waited five minutes for it.
- The button for false positives was used on a physical `SM-G781B`, with the window on Windows. The device confirmed the custom recovery and the patched vbmeta.

### Fixed

- A device in the recovery was called "Android without USB debugging" when ADB was not running on the computer.
- A device in the ADB Sideload of OrangeFox was not detected without ADB, because its USB number is not one of Samsung's.
- A Samsung with a recovery or a system that uses the USB numbers of Google was called a device of another brand when ADB was not running.
- OrangeFox was not recognized as a recovery made from TWRP, so its sideload was not opened with its own command.

## [0.1.0-alpha.8] - 2026-12-30

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. A flash worked on two physical devices, with earlier builds: an `SM-A015M` with the command line on Linux, and an `SM-G781B` with the window on Windows. The new button was tried with simulated and emulated devices only.

### Added

- A custom recovery or vbmeta blocked as incompatible may be a false positive, because it keeps the version of the firmware it was built from. A button right below INCOMPATIBLE now unlocks the flash, after warnings, three confirmations and the model of the device. Official firmware never gets it, and neither does a damaged file, a file that names another device or an image that does not fit its partition.
- The window flashed the complete official firmware on a physical `SM-G781B`, on Windows. The device confirmed all 42 partitions. It is the second device in [the list](COMPATIBILITY.md#tested-devices).

### Changed

- For a custom image, the check of the bootloader revision explains where the number comes from, and no longer says that the device refuses it.

### Fixed

- A vbmeta patched to turn the verification off counted as Samsung's original when it still had the signer block.

## [0.1.0-alpha.7] - 2026-12-30

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. A flash worked on one physical device, an `SM-A015M`, with the command line on Linux and an earlier build. On Windows, the window of 0.1.0-alpha.6 identified a physical `SM-G781B` and a physical `SM-G975F` and analyzed their official firmware, and wrote nothing. No other device was tried.

### Changed

- When a device already used the session of this visit to Download Mode, the window says so and what to do. The error is `DEV-001`, with the steps, and no longer `USB-003`.
- While writing to physical devices is off, Start opens the warning about the risks, where you can allow it. Before, the button was grey with `SEC-001` and the window did not say where the option was.

### Fixed

- On Windows and macOS, a device that entered Download Mode again while Rustodin was closed could stay as an unknown model, because the system may give it the same USB address.

## [0.1.0-alpha.6] - 2026-12-30

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. A flash worked on one physical device, an `SM-A015M`, with the command line on Linux and an earlier build. On Windows, the window of 0.1.0-alpha.5 read a physical `SM-G781B` and its partition table, and wrote nothing. No other device was tried.

### Changed

- The partition check says when the device keeps a second copy of a partition, which a flash leaves as it is.
- A device in Download Mode names its region and not the group of it. Rustodin no longer warns that `EUX` differs from `OXM`: it says that it cannot tell.

### Fixed

- The official firmware of the Galaxy S20 FE 5G, `SM-G781B`, was refused with `PIT-005`, because the device has two partitions called `XBL` and two called `XBL_CONFIG`, one of each in each boot area. The images now go to the first ones. The rule was checked with the partition table of a physical device, and no flash was made yet.

## [0.1.0-alpha.5] - 2026-12-30

Test version, published for Windows, Linux and macOS, on x86-64 and ARM64. A flash worked on one physical device, an `SM-A015M`, with the command line on Linux and an earlier build. No other device, and neither the window nor another system, was tried with a physical device.

### Security

- The technical log no longer keeps what a device says about itself before the session, only its length. It showed the first 32 bytes of that answer, which can hold part of the unique number of the device. Error messages about the connection showed it too. **Do not publish technical logs saved by 0.1.0-alpha.4 or older.**

### Added

- Two or more images of single partitions can go in one flash, such as a recovery and its vbmeta, without joining them in a TAR.
- `--model` in the command line also takes a codename, such as `r8q`.
- The support report has the last operation and, when the current session has nothing to show, the log of the last one that worked with a device.

### Changed

- When a flash is refused, the message says which checks failed.
- The command line says what to do when the model of the device is not known: no device, another mode, a session that was already used or a device that does not answer.
- A bootloader that Android says is locked no longer blocks a recovery or vbmeta image. Modified systems often say so on unlocked devices. Rustodin warns, always, and a device that is really locked refuses the image.
- When any property of Android says that the bootloader is unlocked, that answer wins.
- The simulated device refuses unsigned boot and recovery images, except in the scenario of the unlocked bootloader.
- The first physical device is in the [list of tested devices](COMPATIBILITY.md#tested-devices): a recovery, a vbmeta image and the complete official firmware on an `SM-A015M`, with the command line on Linux.

### Fixed

- Ctrl+C, closing the terminal or ending the program in the middle of a write no longer stops it halfway. Rustodin says so and goes on to the end, because an incomplete partition can leave the device unable to start.
- An incomplete recovery, boot or vbmeta image, such as the one from an interrupted download, is refused when it is opened. It was written, and Rustodin said PASS.
- A failed flash showed 0 B, in the window and in the history. It shows what had been sent.
- A dry run without a device showed 0 B, and passed with no image to check.
- The window can be closed after an internal failure during a flash.
- When the device comes back after a lost cable, the window says to analyze again. It said to click Start, which was blocked.
- The restart after a flash is no longer reported as a lost cable.
- Storage of the type UFS is named in the partition table of newer devices.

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
