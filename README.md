<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
  <img src="assets/banner.svg" width="100%" alt="Rustodin: flash smarter, stay in control">
</picture>

# Rustodin

### Flash smarter. Stay in control.

A cross-platform firmware tool for Samsung Galaxy devices, built with Rust.

🇺🇸 English • [🇧🇷 Português Brasileiro](README.pt-BR.md)

[Features](#-features) •
[Installation](#-installation) •
[Documentation](#-documentation) •
[Roadmap](#%EF%B8%8F-roadmap) •
[Contributing](#-contributing)

[![Rust](https://img.shields.io/badge/Rust-1.95+-F74C00?style=for-the-badge&logo=rust&logoColor=F0F6FC&labelColor=0D1117)](https://www.rust-lang.org)
[![Windows](https://img.shields.io/badge/Windows-x64_%C2%B7_ARM64-38BDF8?style=for-the-badge&labelColor=0D1117)](docs/installation/windows.md)
[![Linux](https://img.shields.io/badge/Linux-x64_%C2%B7_ARM64-38BDF8?style=for-the-badge&logo=linux&logoColor=F0F6FC&labelColor=0D1117)](docs/installation/linux.md)
[![macOS](https://img.shields.io/badge/macOS-Intel_%C2%B7_Apple_Silicon-38BDF8?style=for-the-badge&logo=apple&logoColor=F0F6FC&labelColor=0D1117)](docs/installation/macos.md)

[![Build status](https://img.shields.io/github/actions/workflow/status/RustDroid/rustodin/ci.yml?style=for-the-badge&label=Build&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/RustDroid/rustodin?include_prereleases&style=for-the-badge&label=Release&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/releases)
[![Total downloads](https://img.shields.io/github/downloads/RustDroid/rustodin/total?style=for-the-badge&label=Downloads&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/releases)
[![License](https://img.shields.io/badge/License-MIT_or_Apache--2.0-8B5CF6?style=for-the-badge&labelColor=0D1117)](#-license)

[![Stars](https://img.shields.io/github/stars/RustDroid/rustodin?style=for-the-badge&label=Stars&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin)
[![Forks](https://img.shields.io/github/forks/RustDroid/rustodin?style=for-the-badge&label=Forks&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/forks)
[![Last commit](https://img.shields.io/github/last-commit/RustDroid/rustodin?style=for-the-badge&label=Last%20commit&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/commits)
[![Open issues](https://img.shields.io/github/issues/RustDroid/rustodin?style=for-the-badge&label=Issues&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/issues)
[![Contributors](https://img.shields.io/github/contributors/RustDroid/rustodin?style=for-the-badge&label=Contributors&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/graphs/contributors)

</div>

> [!CAUTION]
> **Pre-release software.** The flash engine passes its tests against the built-in device simulator and was used on **[only two physical devices](COMPATIBILITY.md#tested-devices)** so far, with the command line on Linux and with the window on Windows. Writing to a physical device is off by default and marked experimental.

<details>
<summary><b>Table of contents</b></summary>

- [⚡ Introduction](#-introduction)
- [🖥️ Preview](#%EF%B8%8F-preview)
- [✨ Features](#-features)
- [🛡️ Safety & Compatibility](#%EF%B8%8F-safety--compatibility)
- [📊 Feature Comparison](#-feature-comparison)
- [📦 Installation](#-installation)
- [🚀 Getting Started](#-getting-started)
- [📱 Supported Devices](#-supported-devices)
- [🔍 Firmware Analysis](#-firmware-analysis)
- [🧰 Device Tools](#-device-tools)
- [📖 Documentation](#-documentation)
- [🏗️ Architecture](#%EF%B8%8F-architecture)
- [🔨 Building from Source](#-building-from-source)
- [🗺️ Roadmap](#%EF%B8%8F-roadmap)
- [🤝 Contributing](#-contributing)
- [🔐 Security](#-security)
- [❤️ Acknowledgments](#%EF%B8%8F-acknowledgments)
- [📜 License](#-license)

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ⚡ Introduction

Rustodin is an independent tool for inspecting, checking and installing firmware on Samsung Galaxy devices from Windows, Linux and macOS. If you know Odin3, you already know the essentials: BL / AP / CP / CSC / USERDATA, a log and one Start button. It also installs custom ROMs and updates through ADB Sideload.

What changes is everything around that button. Rustodin reads the firmware before it touches the device, says what it could and could not verify, and refuses to write when it finds a confirmed mismatch.

| | |
|---|---|
| **Safety** | Start is locked when the analysis finds a mismatch. "Not verified" is never shown as "safe". |
| **Transparency** | Every value shows where it came from and how far to trust it. Every error has a code, a cause and a next step. |
| **Performance** | A native binary. Firmware is streamed in small blocks, never loaded whole into memory. |
| **Familiarity** | The slots and the words of Odin3 in a Material 3 Expressive window, with a tutorial for newcomers and a technical mode for repair benches. |
| **Privacy** | Works offline. The internet is used only if you ask it to download ADB. No telemetry. Serial numbers and IMEIs are masked by default. |

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🖥️ Preview

<!-- screenshots:start -->
<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/screenshots/flash-light-en.png">
  <img src="assets/screenshots/flash-dark-en.png" width="100%" alt="The Flash page: device, files and compatibility report, with the log next to them">
</picture>

| **Firmware.** What is inside, and how it compares with the device | **Device.** Information, tools and connection check |
|:---:|:---:|
| <img src="assets/screenshots/firmware-dark-en.png" alt="Firmware. What is inside, and how it compares with the device"> | <img src="assets/screenshots/device-dark-en.png" alt="Device. Information, tools and connection check"> |
| **Guide.** 38 offline guides with search | **Errors.** Cause, next step and state of the device |
| <img src="assets/screenshots/guides-dark-en.png" alt="Guide. 38 offline guides with search"> | <img src="assets/screenshots/error-light-en.png" alt="Errors. Cause, next step and state of the device"> |

<sub>Real application, captured by CI with the built-in simulated device and sample firmware.</sub>
<!-- screenshots:end -->

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ✨ Features

**Legend:** ✅ Implemented and tested in CI · 🧪 Experimental, with little or no validation on hardware · 🟡 Partial · 📋 Planned

<table>
<tr>
<td width="50%" valign="top">

**Core**

| | Feature |
|:---:|---|
| 🧪 | Download Mode detection |
| 🧪 | Firmware flashing |
| 🧪 | ADB Sideload in one step, with the installation logs |
| ✅ | BL, AP, CP, CSC, HOME_CSC, USERDATA |
| ✅ | Real-time progress, speed and ETA |
| ✅ | PIT viewer |
| 🧪 | PIT reading from the device |
| ✅ | Windows, Linux and macOS builds |

</td>
<td width="50%" valign="top">

**Smart firmware analysis**

| | Feature |
|:---:|---|
| ✅ | Detection by content, not by name |
| ✅ | TAR, TAR.MD5, ZIP, LZ4, sparse, IMG |
| ✅ | Integrity verification |
| ✅ | Model and bootloader checks |
| ✅ | Files made for another device are blocked |
| ✅ | Metadata extraction |
| ✅ | Device / firmware comparison |
| ✅ | List of 3,275 Samsung models, by number, name or codename |

</td>
</tr>
<tr>
<td valign="top">

**Device management**

| | Feature |
|:---:|---|
| 🧪 | Device information over ADB |
| 🧪 | Reboot to recovery, download or system, in one button |
| ✅ | Download of ADB from the application |
| 🧪 | Notice when the device is not a Samsung |
| 🧪 | Model in Download Mode, when the device answers |
| 🟡 | USB and driver diagnostics |
| 🧪 | Disconnect detection |
| 📋 | Several devices at once |

</td>
<td valign="top">

**Safety and diagnostics**

| | Feature |
|:---:|---|
| ✅ | Firmware Compatibility Engine |
| ✅ | Dry Run |
| ✅ | Error catalog with codes and fixes |
| ✅ | Structured logs, TXT and JSON export |
| ✅ | Local operation history |
| ✅ | Sanitized support reports |

</td>
</tr>
<tr>
<td valign="top">

**Experience**

| | Feature |
|:---:|---|
| ✅ | Material 3 Expressive, light and dark, six colors |
| ✅ | Animations and motion blur, which can be turned off |
| ✅ | Welcome and short tutorial |
| ✅ | Drag and drop |
| ✅ | Offline guides with search |
| ✅ | English and Brazilian Portuguese |
| ✅ | Beginner and advanced modes |

</td>
<td valign="top">

**Tools**

| | Feature |
|:---:|---|
| ✅ | Local firmware library, favorites |
| ✅ | TAR and image inspector |
| ✅ | SHA-256 and MD5 calculator |
| ✅ | Portable mode |
| 📋 | Update check, only on request |

</td>
</tr>
</table>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🛡️ Safety & Compatibility

> [!WARNING]
> Flashing firmware may erase your data or leave the device unable to start. No tool can remove that risk. Check compatibility and back up first.

> [!IMPORTANT]
> Rustodin is an independent project. It is not affiliated with, endorsed by or supported by Samsung Electronics.

> [!NOTE]
> What Rustodin can verify depends on the model, the firmware and the mode the device is in. Download Mode exposes far less than Android does.

Every analysis ends in one of four states:

| State | Meaning | Start button |
|---|---|---|
| 🟢 **Compatible** | No known incompatibility was found. | Enabled |
| 🟡 **Attention** | Something needs your decision, such as likely data loss. | Enabled after you confirm |
| 🔴 **Incompatible** | A mismatch was confirmed. | Blocked, with the exceptions below |
| ⚪ **Not verified** | An essential fact is unknown. | Blocked for physical devices |

**The two exceptions.** Both ask for three confirmations and for the model, after the warnings about the risks:

- Firmware with the marks of an official one, intact and with a matching MD5, that just was not recognized as being for this device.
- A custom recovery or vbmeta blocked for the version of the firmware it was built from, which may be a false positive. The button is right below **INCOMPATIBLE**.

A damaged file, an image that does not fit its partition or official firmware with an older bootloader stays blocked.

**A file for another device.** If the file says inside that it is for another codename, it is not even loaded. If only its name says so, Rustodin asks. Not every file has this information.

**Custom recovery and vbmeta.** Rustodin warns before the flash, and you can hide that warning. The image only works with the bootloader unlocked in the official way.

**What Rustodin will not do.** It does not bypass FRP, Knox, KG, RMM, Secure Boot, signatures or administrator locks. It does not repartition, erase NAND, change region codes or touch warranty flags. It does not retry a failed write on its own.

**Known limits.** An MD5 footer only shows that a file was not damaged in transit; it says nothing about who made it. In Download Mode, battery level and Android version are not available. Press reports from 2026 describe recent Galaxy models on One UI 8.5 restricting Download Mode; the details conflict and are tracked in [COMPATIBILITY.md](COMPATIBILITY.md). Newer devices may ask for an authentication that no public source describes: Rustodin reads from them and refuses to flash them.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📊 Feature Comparison

| Feature | Odin3 | Heimdall | Rustodin |
|---|:---:|:---:|:---:|
| Windows | ✅ | ✅ | 🧪 |
| Linux | ❌ | ✅ | 🧪 |
| macOS | ❌ | ✅ | 🧪 |
| Source available | ❌ | ✅ | ✅ |
| Validated on real devices | ✅ | ✅ | 🟡 |
| Native GUI | ✅ | ✅ | ✅ |
| Dark mode | ❔ | ❌ | ✅ |
| Firmware auto detection | ❔ | ❌ | ✅ |
| Reads stock `.tar.md5` directly | ✅ | ❌ | ✅ |
| Firmware compatibility check | ❔ | 🟡 | ✅ |
| Advanced error diagnostics | ❔ | 🟡 | ✅ |
| Flash simulation | ❔ | ❌ | ✅ |
| Integrated documentation | ❔ | ❌ | ✅ |
| Device information | ❔ | 🟡 | 🧪 |
| Firmware manager | ❔ | 🟡 | ✅ |
| Recovery reboot | ❔ | ❌ | 🧪 |
| ADB Sideload | ❔ | ❌ | 🧪 |
| Structured logging | ❔ | ❌ | ✅ |
| Multilingual interface | ❌ | ❌ | ✅ |

✅ Supported · 🟡 Partial · 🧪 Experimental · 📋 Planned · ❌ Unsupported · ❔ Unverified

<sub>Heimdall was checked against its public source code (last upstream commit: March 2021). Its 🟡 marks: packages list target devices without checking them, verbose mode prints libusb errors, `detect --verbose` prints USB descriptors, and it can build its own package format. Odin3 is closed source and undocumented, so anything we could not confirm is ❔. Samsung's separate command-line tool for Linux, Odin4, is not Odin3.</sub>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📦 Installation

<div align="center">

[<img src="assets/badges/windows.svg" height="60" alt="Windows, x86-64 and ARM64">](docs/installation/windows.md)
[<img src="assets/badges/linux.svg" height="60" alt="Linux, x86-64 and ARM64">](docs/installation/linux.md)
[<img src="assets/badges/macos.svg" height="60" alt="macOS, Intel and Apple Silicon">](docs/installation/macos.md)

</div>

> [!NOTE]
> **Only test versions are published**, on the [Releases page](https://github.com/RustDroid/rustodin/releases). Packages of newer code are built by CI and are available, to signed-in GitHub users, as artifacts of each [Packages run](https://github.com/RustDroid/rustodin/actions/workflows/packages.yml).

| Platform | Architecture | Package | Download |
|---|---|---|---|
| Windows | x86-64 | Installer `.exe`, portable `.zip` | Test version: [download](https://github.com/RustDroid/rustodin/releases) |
| Windows | ARM64 | Installer `.exe`, portable `.zip` | Test version: [download](https://github.com/RustDroid/rustodin/releases) |
| Linux | x86-64, ARM64 | AppImage, `.deb`, `.rpm`, `.tar.gz` | Test version: [download](https://github.com/RustDroid/rustodin/releases) |
| Arch Linux | x86-64 | `.pkg.tar.zst`, or [PKGBUILD](packaging/arch/PKGBUILD) | Test version: [download](https://github.com/RustDroid/rustodin/releases) |
| macOS | Apple Silicon, Intel | `.dmg` | Test version: [download](https://github.com/RustDroid/rustodin/releases) |

<details>
<summary><b>Windows</b></summary>

1. Install Samsung's official USB driver so the device shows up in Download Mode.
2. Run the installer, or unzip the portable build anywhere. The portable build keeps its data next to the executable.
3. The binaries are not code-signed yet, so SmartScreen will warn you. Check the SHA-256 first.

Driver options and conflicts: [docs/installation/windows.md](docs/installation/windows.md)

</details>

<details>
<summary><b>Linux</b></summary>

```bash
sudo apt install ./rustodin_*.deb        # Debian, Ubuntu, Mint
sudo dnf install ./rustodin-*.rpm        # Fedora
sudo pacman -U ./rustodin-*.pkg.tar.zst  # Arch, CachyOS, EndeavourOS, Manjaro
chmod +x Rustodin-*.AppImage && ./Rustodin-*.AppImage
```

These three packages install the udev rule. For the AppImage or tarball, install it once so you never need to run Rustodin as root:

```bash
sudo cp packaging/linux/60-rustodin.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

More: [docs/installation/linux.md](docs/installation/linux.md)

</details>

<details>
<summary><b>macOS</b></summary>

1. Open the DMG for your processor and drag Rustodin to Applications.
2. The app is not notarized yet. After the first refusal, open **System Settings → Privacy & Security** and choose **Open Anyway**.

Known USB limits and signing: [docs/installation/macos.md](docs/installation/macos.md)

</details>

<details>
<summary><b>Verify a download with SHA-256</b></summary>

Each build ships a `SHA256SUMS.txt`.

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS.txt  # macOS
```

```powershell
Get-FileHash .\Rustodin-setup-x64.exe -Algorithm SHA256   # compare with SHA256SUMS.txt
```

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🚀 Getting Started

1. **Back up.** Assume anything on the device can be lost.
2. **Drop the firmware folder** on the window. BL, AP, CP and CSC fill themselves in when identification is reliable.
3. **Connect the device** with Android running and USB debugging authorized. Rustodin reads the exact model, bootloader and CSC.
4. **Analyze** and read the report. Nothing is written.
5. **Restart into Download Mode** with the Restart button, and decide from there.

**Custom ROM or update in a ZIP?** On the **Sideload** page, choose the file and confirm once. The device restarts into the recovery, receives the package, and the installation logs come to the computer when the recovery allows it.

No device at hand? Turn on the simulator in **Settings**. It runs the whole flow against a built-in simulated device, with sample firmware, and also rehearses a flash without writing.

The same engine is available on the command line:

```bash
rustodin-cli analyze ~/Downloads/firmware
rustodin-cli dry-run ~/Downloads/firmware --pit device.pit
rustodin-cli flash ~/Downloads/firmware --simulate disconnect
rustodin-cli sideload rom.zip --confirm
rustodin-cli devices
rustodin-cli explain FW-BOOT-002
```

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📱 Supported Devices

**Only two devices were flashed so far.** To add yours, fill in [the compatibility report](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml). Steps that only read are enough.

| Model | Bootloader | System | Level | What was tested |
|---|---|---|---|---|
| Galaxy A01, `SM-A015M` | `A015MUBS5CWI3` | Linux | Confirmed | Recovery, vbmeta and the complete official firmware. The device started afterwards. [Log](docs/compatibility/sm-a015m-a015mubs5cwi3.txt) |
| Galaxy S20 FE 5G, `SM-G781B` | `G781BXXSFHXL1` | Windows | Partial | The complete official firmware, then a custom recovery and a patched vbmeta, with the window. The device confirmed every partition. Whether Android started was not reported |

| Level | Meaning |
|---|---|
| Confirmed | Complete firmware flashed on hardware, with a published log |
| Partial | Flash finished, but only some images were tested, the start afterwards was not reported, or the log is not public |
| Read-only | Detection, identification and PIT reading confirmed; no write attempted |
| Simulated | Works with the simulator only. **This is where every other device is today.** |
| Blocked | The device or its policy refuses Download Mode operations |

The matrix lives in [COMPATIBILITY.md](COMPATIBILITY.md).

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔍 Firmware Analysis

Drop a file or a folder and Rustodin works out what it is from its bytes: TAR and ZIP structure, LZ4 frames, sparse image headers, Android boot headers, AVB metadata and Samsung signer blocks. File names are used only as supporting evidence, and labeled that way.

| Extracted | Main source | Confidence |
|---|---|---|
| Slot (BL, AP, CP, CSC) | Archive contents | High |
| Android version, security patch, build | AVB properties, boot header | High |
| Model, bootloader revision, build month | Firmware version string | Medium: community-documented format |
| Device the file was made for | Codename inside the image or the package | High. The name of the file is only a hint |
| CSC vs HOME_CSC | Archive contents plus name | Medium: treated as data-erasing when in doubt |

Archives are read as hostile input: path traversal, links, decompression bombs, truncated images and oversized headers are rejected with a specific error.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🧰 Device Tools

| Tool | Requires | How |
|---|---|---|
| Reboot to Recovery, Download Mode or system | Authorized ADB | The documented `reboot:` service |
| Download ADB | Internet and `curl` | Fixed version from Google, checked with SHA-256. Only when you ask |
| Refresh device information | Authorized ADB | System properties, battery and storage services |
| ADB Sideload | Authorized ADB or a recovery | The documented `sideload-host:` service. Off in Download Mode |
| Installation logs | A recovery that gives access to them, such as TWRP | Copies `/tmp/recovery.log` and what the recovery left in `/cache` |
| Identify in Download Mode | USB access | Read-only query, sent once when the device appears. **Settings** turns it off |
| USB check, driver diagnostics | Nothing | Local inspection; nothing is sent to the device |

A tool that cannot work in the current mode is disabled and says why.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📖 Documentation

| Document | What it covers |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | Download Mode protocol, PIT and firmware formats, with sources and confidence |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, data flow, design decisions |
| [COMPATIBILITY.md](COMPATIBILITY.md) | Device matrix and compatibility rules |
| [ERRORS.md](ERRORS.md) | Every error code, its cause and its fix |
| [BUILD.md](BUILD.md) | Building and packaging on each system |
| [Troubleshooting](docs/troubleshooting/README.md) | Device not detected, drivers, permissions |
| [Testing](docs/development/testing.md) | Test suites, simulator, fuzzing |

Guides for beginners, stock firmware, custom recovery and troubleshooting are built into the app and live in [`guides/`](guides/README.md).

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🏗️ Architecture

The interface never talks to USB, and the engine never knows a window exists. The CLI and the desktop app are two front ends over the same crates.

```mermaid
flowchart TB
    UI["Rustodin Desktop"]:::front
    CLI["rustodin-cli"]:::front
    APP["Application<br/>state · selection · session"]:::front

    subgraph engine [Engine]
        direction TB
        FLASH["Flash Engine<br/>plan · dry run · write"]:::core
        VALID["Compatibility Engine"]:::core
        FW["Firmware Analyzer"]:::core
        PIT["PIT"]:::core
        PROTO["Download Mode protocol"]:::core
    end

    subgraph links [Device links]
        USB["USB Manager"]:::link
        ADB["ADB client"]:::link
        SIM["Simulator"]:::sim
    end

    subgraph shared [Shared services]
        DIAG["Diagnostics"]:::base
        LOG["Logging"]:::base
        STORE["Storage"]:::base
        CORE["Core types · state machine"]:::base
    end

    DEV(["Samsung device"]):::device

    UI --> APP
    CLI --> APP
    APP --> FLASH & ADB & USB & STORE
    FLASH --> VALID & PROTO
    VALID --> FW & PIT
    PROTO -->|Transport| USB & SIM
    USB <--> DEV
    ADB <--> DEV
    engine --> shared

    classDef front fill:#8B5CF6,stroke:#0D1117,color:#F0F6FC
    classDef group fill:none,stroke:#8B949E
    classDef core fill:#F74C00,stroke:#0D1117,color:#F0F6FC
    classDef link fill:#38BDF8,stroke:#0D1117,color:#0D1117
    classDef sim fill:#F0F6FC,stroke:#38BDF8,color:#0D1117,stroke-dasharray:4 3
    classDef base fill:#0D1117,stroke:#8B949E,color:#F0F6FC
    classDef device fill:#F0F6FC,stroke:#0D1117,color:#0D1117
    class engine,links,shared group
```

<details>
<summary><b>Repository layout</b></summary>

```text
Rustodin/
├── crates/
│   ├── rustodin-core/         Types, state machine, privacy masking, i18n
│   ├── rustodin-diagnostics/  Error catalog and support reports
│   ├── rustodin-logging/      Structured log, filters, TXT and JSON export
│   ├── rustodin-pit/          Partition table parser
│   ├── rustodin-firmware/     Archive, image and metadata analysis
│   ├── rustodin-protocol/     Download Mode session over any transport
│   ├── rustodin-usb/          Detection and USB / serial transports
│   ├── rustodin-adb/          Client for the local ADB server
│   ├── rustodin-validator/    Firmware Compatibility Engine
│   ├── rustodin-flash/        Plan, dry run and flash execution
│   ├── rustodin-simulator/    Simulated Samsung device
│   ├── rustodin-storage/      Settings, history, firmware library
│   ├── rustodin-guides/       Offline guides and their diagrams
│   ├── rustodin-app/          The application without a window
│   ├── rustodin-ui/           Desktop application
│   └── rustodin-cli/          Command-line application
├── assets/                    Brand and screenshots
├── docs/                      Installation, development, troubleshooting
├── fuzz/                      Fuzz targets for the file parsers
├── guides/                    In-app guides, pt-BR and en-US
├── locales/                   Interface and error texts
├── packaging/                 Windows, Linux and macOS packaging
└── scripts/                   Generators and checks for documents and translations
```

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔨 Building from Source

**You need** Rust 1.95 or newer and Git. Linux also needs a C linker; Windows needs the MSVC Build Tools; macOS needs the Xcode Command Line Tools.

```bash
# Debian / Ubuntu
sudo apt install build-essential
# Fedora
sudo dnf install gcc
```

```bash
git clone https://github.com/RustDroid/rustodin.git
cd rustodin

cargo run -p rustodin-ui                 # debug build, opens the app
cargo build --release --workspace        # target/release/rustodin and rustodin-cli
```

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Installers and cross-architecture builds: [BUILD.md](BUILD.md). CI runs these same commands.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🗺️ Roadmap

A box is checked only when the work is finished **and** its tests pass in CI.

<!-- roadmap:start -->
**Phase 1: Foundation**

- [x] Project architecture
- [x] Cargo workspace
- [x] Branding and visual identity
- [x] Native desktop interface
- [x] Logging infrastructure

**Phase 2: Device support**

- [ ] USB communication, written and waiting for hardware validation
- [ ] Device identification, written and waiting for hardware validation
- [ ] Authorized ADB integration, written and waiting for hardware validation
- [ ] ADB Sideload, written and waiting for hardware validation
- [x] Device information dashboard

**Phase 3: Firmware management**

- [x] Firmware parser
- [x] Automatic firmware detection
- [x] Integrity verification
- [x] Compatibility engine
- [x] Firmware comparison

**Phase 4: Flashing**

- [x] Dry Run simulator
- [ ] Flash engine, flashed official firmware on one device and waits for others
- [x] Progress monitoring
- [x] Error diagnostics
- [ ] Hardware validation, started with one device

**Phase 5: Distribution**

- [x] Windows builds
- [x] Linux builds
- [x] macOS builds
- [ ] First public release
- [x] Integrated documentation
- [ ] Stable release
<!-- roadmap:end -->

Details and next steps: [ROADMAP.md](ROADMAP.md)

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🤝 Contributing

You do not need to write Rust to help.

- **Found a bug?** Open a [bug report](https://github.com/RustDroid/rustodin/issues/new?template=bug_report.yml) with the sanitized report the app creates for you.
- **Have a Samsung device?** A [compatibility report](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml) with read-only steps is the most valuable contribution right now.
- **Speak another language?** Copy `locales/en-US` and `guides/en-US`, translate, and open a pull request.
- **Have an idea?** Start with a [feature request](https://github.com/RustDroid/rustodin/issues/new?template=feature_request.yml).
- **Want to code?** [CONTRIBUTING.md](CONTRIBUTING.md) covers setup, style, tests and pull requests.

<a href="https://github.com/RustDroid/rustodin/graphs/contributors"><img src="https://contrib.rocks/image?repo=RustDroid/rustodin" alt="Avatars of the project's contributors"></a>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔐 Security

Report vulnerabilities privately, as described in [SECURITY.md](SECURITY.md). Requests to bypass device protections are out of scope and will be closed.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ❤️ Acknowledgments

Rustodin is an independent implementation, made possible by people who published what they learned:

- [Heimdall](https://github.com/Benjamin-Dobell/Heimdall) by Benjamin Dobell (MIT), the first open implementation of the protocol.
- [samsung-docs](https://github.com/Samsung-Loki/samsung-docs) and [Thor](https://github.com/Samsung-Loki/Thor) by the Samsung-Loki project (MPL-2.0).
- The Android Open Source Project, for the ADB, sparse image, boot image and AVB specifications.
- [egui](https://github.com/emilk/egui) and [nusb](https://github.com/kevinmehall/nusb), which the app and its USB layer are built on.

No code was copied from these protocol projects. [PROTOCOL.md](PROTOCOL.md) records what each fact is based on.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📜 License

Rustodin is free software, under the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), whichever you prefer. Unless you say otherwise, what you contribute is licensed in the same way.

The Noto fonts in `assets/fonts` have their own license, the [SIL Open Font License 1.1](assets/fonts/OFL.txt). The icons are [Material Symbols](https://github.com/google/material-design-icons) by Google, under the Apache License 2.0.

<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/footer-light.svg">
  <img src="assets/footer.svg" width="100%" alt="">
</picture>

Built with 🦀 Rust and powered by the community.

⭐ If you find Rustodin useful, consider giving it a star!

[Back to top](#rustodin)

<sub>Rustodin is an independent project with no affiliation to Samsung Electronics. Samsung, Galaxy, Odin and Knox are trademarks of their respective owners.</sub>

</div>
