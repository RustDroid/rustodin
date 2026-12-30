# Compatibility

## Tested devices

**Two devices so far**: one with the command line on Linux, and one with the window on Windows. macOS was not tested with a physical device yet.

| Model | Android | Bootloader | System and driver | Level | What was tested |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Galaxy A01, `SM-A015M` | 12 | `A015MUBS5CWI3` | Linux | Confirmed | The complete official firmware: BL, AP, CP and the `CSC` that erases the data. The device confirmed all 27 partitions and started afterwards. [Log](docs/compatibility/sm-a015m-a015mubs5cwi3.txt) |
| Galaxy S20 FE 5G, `SM-G781B` | 13 | `G781BXXSFHXL1` | Windows | Partial | The complete official firmware, 11.1 GB in 5 minutes and 34 seconds. The device confirmed all 42 partitions. Then a custom recovery and a patched vbmeta, unlocked as a false positive. Whether Android started was not reported |

The row of the `SM-A015M` was reported by a member of the project in December 2026. Before the complete firmware, a recovery and a vbmeta image were flashed on it, and their SHA-256 was checked afterwards. The log is in Portuguese and leaves out the records of single packets.

The row of the `SM-G781B` comes from the log and the pictures of a tester, with the window of 0.1.0-alpha.7 in December 2026. The log has every partition and the final result. After the flash, the device went back to Download Mode, so nothing shows whether Android starts. With 0.1.0-alpha.8, the same tester flashed OrangeFox and a vbmeta patched from an older firmware, through the button for false positives. The device confirmed both partitions.

| Level | Meaning |
| :--- | :--- |
| Confirmed | A complete firmware was flashed, the device started, and the log is public |
| Partial | A flash finished, but only some images were tested, the start afterwards was not reported, or the log is not public |
| Read-only | Detection, identification and reading of the partition table work. Nothing was written |
| Simulated | Works only with the simulator |
| Blocked | The device or its policy refuses Download Mode operations |

To add a device, fill in the [device report](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml). Steps that only read are enough, and safe. [How to test](docs/compatibility/README.md) explains each one.

A success in the simulator is never evidence for this table.

## Recent restrictions

Press reports from 2026 say that Samsung restricted Download Mode on recent models. They disagree on the details, and no statement by Samsung was found.

| Report | What it says |
| :--- | :--- |
| [Android Headlines](https://www.androidheadlines.com/2026/03/samsung-disables-odin-download-mode-galaxy-phones-s26-z-fold-7.html), 11 March 2026 | One UI 8.5 disabled Odin and removed Download Mode on the Galaxy S26 series and Z Fold 7 |
| [Wikipedia](https://en.wikipedia.org/wiki/Odin_%28firmware_flashing_software%29), quoting Android Authority of 12 March 2026 | Maintenance mode has to be turned on first |

On such a device, Rustodin can do no more than the device allows, and will not try to go around it.

Newer devices may also ask for an authentication that no public source describes. When a device reports such a [version of the protocol](PROTOCOL.md#session-command-64), Rustodin reads from it and refuses to flash it.

## Known models

Rustodin has a list of 3,275 Samsung model numbers with their names, made by [`scripts/models.py`](scripts/models.py) from the [list Google publishes](https://support.google.com/googleplay/answer/1727131) of devices with Google Play. It covers phones, tablets, watches and the older `GT`, `SCH`, `SGH`, `SPH` and Japanese numbers.

The list only gives names to numbers. A model outside it, because it is newer or was never sold with Google Play, is accepted and analyzed the same way. **Being in the list says nothing about flashing it.**

## How the analysis decides

Each check has one of four results: passed, attention, failed or unknown. The verdict comes from all of them together:

| Verdict | Condition | Start |
| :--- | :--- | :--- |
| 🔴 Incompatible | At least one check failed | Blocked |
| ⚪ Not verified | A critical check is unknown | Blocked for physical devices |
| 🟡 Attention | A check needs the user's judgement | Allowed after confirmation |
| 🟢 Compatible | Every critical check passed | Allowed after confirmation |

Two kinds of block can be lifted by the user, after several warnings: official firmware that is intact and was only not recognized as being for the device, and a custom recovery or vbmeta that was built from an older firmware. [How that is decided](ARCHITECTURE.md#the-two-exceptions-to-a-blocked-flash).

A recovery or vbmeta image on its own names no model, so that check asks for attention and does not block. When Android says that the bootloader is locked, the analysis warns and leaves the decision to you, because modified systems often say so on an unlocked device. If it really is locked, the device refuses the image.

No verdict means "safe". 🟢 says that no known incompatibility was found.

| Check | What it compares | Critical |
| :--- | :--- | :---: |
| Model | Exact model of the device and of the firmware. Similar models are different models | Yes |
| Packages | Whether BL, AP, CP and CSC are present and from the same model | |
| Integrity | MD5 of `.tar.md5` files, structure of the others | Yes |
| Contents | Whether each file really belongs in its slot, whatever its name says | |
| Bootloader revision | Installed revision against the one in the firmware. Going back is blocked. In a custom image it may be a false positive, because the image keeps the version of the firmware it was built from | Yes |
| Release | Whether BL, AP and CSC are from one release | |
| Android version | Updates and downgrades | |
| Security patch | Newer or older than the installed one | |
| Region | CSC of the device against the firmware | |
| Partitions | Whether each image has a destination and fits in it | Yes |
| Partition table | Table in the firmware against the one on the device | |
| User data | Whether the selection erases data | |
| Signature | Whether Samsung's signature block exists. Only the bootloader can verify it | |
| Battery | At least 50%, when the level is known | |
| Mode | Whether the device is in Download Mode | |

## Systems

| System | Built and tested by CI | USB access |
| :--- | :--- | :--- |
| Windows 10 and 11, x86-64 and ARM64 | See the [CI page](https://github.com/RustDroid/rustodin/actions/workflows/ci.yml) | COM port of Samsung's driver, or WinUSB |
| Linux, x86-64 and ARM64 | See the [CI page](https://github.com/RustDroid/rustodin/actions/workflows/ci.yml) | Direct, with the udev rule |
| macOS 11 or newer, Intel and Apple Silicon | See the [CI page](https://github.com/RustDroid/rustodin/actions/workflows/ci.yml) | Direct |

CI has no Samsung device. It proves that the program builds, starts and passes its tests on these systems, and nothing about USB.
