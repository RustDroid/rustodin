# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

First development version. Nothing was tested on a physical device.

### Added

- Desktop application and command line over the same engine, in English and Brazilian Portuguese.
- Identification of BL, AP, CP, CSC, HOME_CSC and USERDATA packages by their contents. TAR, TAR.MD5, ZIP, LZ4, sparse and boot images.
- Compatibility analysis with four verdicts and a reason for each check.
- Dry run that goes through the whole process without writing.
- Download Mode protocol: handshake, session, partition table and image transfer.
- Simulated device with seven scenarios, including disconnection, timeout and write failures.
- Experimental flashing of physical devices, off by default.
- Device information and restart through ADB.
- Error catalog with causes and solutions, structured log, and support report without personal data.
- Firmware library, comparison, contents viewer, checksum tool and history.
- 36 offline guides in each language.
- Packages for Windows, Linux and macOS, on x86-64 and ARM64.
