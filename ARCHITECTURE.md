# Architecture

Rustodin is a Cargo workspace. The desktop application and the command line are two front ends over the same engine, and neither contains rules of its own.

## Principles

1. **The engine decides, the interface shows.** Every safety rule is in a crate below the interface, so the command line cannot be used to skip one.
2. **Unknown is not safe.** A check that could not run says so. It never counts as passed.
3. **A write needs a token.** The protocol crate refuses to send an image without a `WriteAuthorization`. For a physical device, the only constructor requires three things: the experimental setting, an analysis that allows it, or an explicit acceptance in the one case described below, and a confirmation by the user for that very operation.
4. **Firmware and devices are untrusted input.** Parsers have limits, never allocate from a length they read without checking it, and are fuzzed.
5. **Nothing leaves the computer.** The only network code is the client for the ADB server on `127.0.0.1`. When the user asks for ADB, `curl` downloads one fixed file from Google, and nothing is sent.

## Crates

| Crate | Responsibility | Depends on |
| :--- | :--- | :--- |
| `rustodin-core` | Model numbers, version strings, facts with source and confidence, state machine, translations, masking of identifiers | |
| `rustodin-pit` | Partition table and Samsung signer block | core |
| `rustodin-firmware` | Archives, images, metadata, checksums, slot assignment | core, pit |
| `rustodin-protocol` | Download Mode session over any `Transport` | pit |
| `rustodin-diagnostics` | Error codes, explanations, support report | core, firmware, pit, protocol |
| `rustodin-logging` | Structured log, filters, export, session files | core, diagnostics |
| `rustodin-validator` | Compatibility engine | core, diagnostics, firmware, pit |
| `rustodin-usb` | Detection, bulk transport, serial transport on Windows | core, diagnostics, protocol |
| `rustodin-adb` | Client for the local ADB server, the sideload with the logs of the recovery, the start of the server for a connected device, and the download of ADB on request | core, diagnostics |
| `rustodin-flash` | Flash plan, transfer, speed and time estimate | core, diagnostics, firmware, pit, protocol, validator |
| `rustodin-simulator` | A simulated device that speaks the protocol, and sample firmware | core, firmware, pit, protocol |
| `rustodin-storage` | Settings, history, library, device lock | core, diagnostics, firmware |
| `rustodin-guides` | Offline guides and their diagrams | core |
| `rustodin-app` | The application without a window: one `App` with the state, the selection, the device and the open session | all of the above except guides |
| `rustodin-cli` | Command line | app |
| `rustodin-ui` | Desktop application | app, guides |

## Threads

```mermaid
flowchart LR
    W["Window thread<br/>draws, never waits"] -->|Command| A["Application thread<br/>owns App"]
    A -->|Event| W
    A --> D["Device and files"]
    A --> L["Log hub"]
    L --> W
```

`App` is synchronous: each method runs to the end on the thread that called it. The command line calls it directly. The desktop application runs it on one worker thread, sends it `Command` values and draws the `Snapshot` it receives, so a slow device never freezes the window. File dialogs and the checksum tool use short-lived threads of their own.

There is no async runtime. One device, one open session and one operation at a time need two threads, not a scheduler.

## State machine

`rustodin-core` defines every allowed transition, and refuses any other with `SYS-001`. This is the main path. Files can also be loaded and analyzed without a device, and reading or checking can always go back to where it started.

```mermaid
stateDiagram-v2
    [*] --> Disconnected
    Disconnected --> Connected
    Connected --> Identifying
    Identifying --> Connected
    Connected --> LoadingFirmware
    LoadingFirmware --> Validating
    Validating --> Ready
    Ready --> Simulating
    Simulating --> Ready
    Ready --> Preparing
    Preparing --> Flashing
    Flashing --> Verifying
    Verifying --> Completed
    Preparing --> Failed
    Flashing --> RecoveryRequired
    Verifying --> RecoveryRequired
```

While the state is `Flashing` or `Verifying`, the window refuses to close, there is nothing to cancel, and no other command is accepted.

## A flash, step by step

1. The files are identified by their contents and placed in slots.
2. The analysis verifies checksums and compares firmware and device.
3. The session opens and the partition table is read from the device.
4. The plan is built: each image is decoded to the end, checked, and matched with a partition. A failure here writes nothing.
5. Only then is the write authorized. Images are streamed in blocks and decompressed on the way.
6. The device confirms each sequence. Any failure ends the operation. A failed write is never repeated automatically, because the state of the partition is unknown at that point.
7. The session closes. The device restarts only after a success, and only if the user asked for it.

## A sideload, step by step

1. The package is read: signature, codenames and version. A package for another device is refused. When only its name is about another device, it needs one more confirmation.
2. The user confirms once. Without that, nothing restarts.
3. Rustodin restarts the device into the sideload and waits. While the device is in Download Mode or the simulator is on, this is refused.
4. The recovery asks for blocks of the package, and checks the signature itself.
5. The end of the transfer proves nothing, so the result comes from the log of the recovery. Without a log, the operation ends as **sent**, never as a success.
6. The logs are saved without the serial number.

## Which device a file is for

`origin.rs` in `rustodin-firmware` collects what a file says about its device, and `Origin::fit` compares that with the connected one. The evidence, from the best to the weakest:

| Where | What |
| :--- | :--- |
| Sideload package | `pre-device` in the metadata, the checks of the updater script, `anykernel.sh`, or the recovery inside |
| vbmeta and boot images | The build fingerprint in the AVB properties, and the model in Samsung's signer block |
| Recovery | `ro.product.device` and similar properties in the ramdisk |
| CSC package | The codename in the name of the partition table |
| Name of the file | Only a hint. It never refuses a file |

`App::load` and `App::choose_sideload` drop a file whose contents name another device, with `FW-014`. A file with only a suspicious name waits in `Snapshot::doubtful` for an answer. The validator repeats the comparison, because the device may be connected after the file is chosen, and no button lifts that block. Custom images are compared by design, since one image often serves several model numbers. Official firmware is compared by the exact model.

## The window

The look follows Material 3 Expressive, drawn with egui. `palette.rs` makes every color from one accent, by lightness, and tests check the contrast of each pair in each theme. `theme.rs` applies them, `widgets.rs` has the controls, and each page is a file in `views`. The icons are a font with only the ones in use, made by `scripts/icons.py`.

`motion.rs` has the animations. The controls go straight to their final place, and what moves is a copy of what was drawn, so a click never waits. The movement is a spring with the numbers of Material 3. The motion blur is what a camera would see with its shutter open. Cards and buttons get their exact blur in one mesh. Letters and icons are drawn as several faint copies, and a computer that cannot keep up gets fewer of them. Nothing is redrawn after a movement ends.

## The two exceptions to a blocked flash

`Report::exception` in the validator decides when the user may go on in spite of the analysis, and `App::flash` checks it again. The window asks for three confirmations and for the model first.

**`UnrecognizedFirmware`**: an official firmware that is only *not recognized* as being for the device. All of this must be true:

- every package has a verified MD5 and a Samsung version;
- the images that start the device have Samsung's signer block, and none is missing it;
- the only checks that failed are the model, or a bootloader revision that is unknown.

**`CustomImage`**: a custom recovery or vbmeta that may be a false positive. All of this must be true:

- every file is a recovery or a vbmeta, and none is Samsung's original. An image without the signer block is custom, and so is a vbmeta whose flags turn the verification off, because a patched one usually keeps the block;
- the only checks that failed are the bootloader revision and the models of the files together. Both come from the version of the firmware that the image was built from.

In both cases, a damaged file, a file that names another device, or an image without a partition or too large for it is never accepted. Neither is an older bootloader in anything from Samsung. The command line does not offer the exceptions at all.

## Threads

The window draws and nothing else. One thread runs the application, one looks for devices once a second, and long reads have their own. The search stops while an operation runs. A click never waits for it.

## Why these dependencies

| Choice | Reason | Rejected |
| :--- | :--- | :--- |
| egui / eframe, with DirectX 12 on Windows and OpenGL elsewhere | On Windows, OpenGL depends on the graphics driver and may be slow or missing. Native window, one binary, accessibility tree, and the real interface can be tested and photographed without a screen | Slint: its licence options would constrain a project whose licence is still open. Iced: a close alternative; the test harness of egui, which drives and photographs the real window in CI, decided it. |
| nusb | Pure Rust USB access, no C library to ship | rusb: needs libusb on every system |
| serialport, Windows only | Samsung's Windows driver exposes a COM port, not the raw interface | Replacing the driver with WinUSB for the user |
| `curl` of the system for the one download | Windows, macOS and nearly every Linux have it | A TLS library in the program, for a single file |
| Own ADB client | A few hundred lines that talk to the local server over TCP | Running `adb` and reading its text |
| JSON files | Settings, library and history are small and readable | SQLite: a C library for a few hundred records |
| Own log | Each line needs a translation key, an operation, an error code and a device, and is filtered live | `tracing`: another layer would still be needed for all of that |
| No Tokio | See Threads | |

## Where things are stored

| System | Folder |
| :--- | :--- |
| Windows | `%APPDATA%\rustodin\data` |
| Linux | `~/.local/share/rustodin` |
| macOS | `~/Library/Application Support/rustodin` |

The variable `RUSTODIN_HOME` changes the folder. In portable mode, which an empty file named `rustodin-portable` next to the program turns on, everything goes to `rustodin-data` in the same folder. The folder holds `settings.json`, `library.json`, `history.jsonl`, `logs/` and, if the simulator was used, `samples/`.
