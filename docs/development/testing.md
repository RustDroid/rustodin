# Testing

```bash
cargo test --workspace
```

No device is needed, and no test touches a real one.

## What is tested

| Kind | Where |
| :--- | :--- |
| Units | Next to the code |
| Damaged and hostile files, and files over 4 GB | `crates/rustodin-firmware/tests/hostile.rs` |
| Memory use, on Linux | `crates/rustodin-firmware/tests/memory.rs` |
| Protocol against the simulator | `crates/rustodin-simulator/tests/protocol.rs` |
| Flash with failures in the middle | `crates/rustodin-flash/tests/flash.rs` |
| Compatibility rules | `crates/rustodin-validator/tests/engine.rs` |
| Whole operations | `crates/rustodin-app/tests/app.rs` |
| Ctrl+C and closing the terminal in the middle of a write | `crates/rustodin-app/tests/interrupt.rs` |
| Command line | `crates/rustodin-cli/tests/cli.rs` |
| USB, with an emulated device on the bus of Linux | `crates/rustodin-usb/src/emulated.rs`, `crates/rustodin-cli/tests/emulated.rs` |
| The real window | `crates/rustodin-ui/tests/window.rs` |
| Guides and links between them | `crates/rustodin-guides/tests/guides.rs` |

## Simulator

`rustodin-simulator` is a device that speaks the protocol byte by byte. It remembers what was written, so a test can compare it with the firmware.

| Scenario | What happens |
| :--- | :--- |
| `success` | Everything works |
| `incompatible-firmware` | The firmware is for another model |
| `disconnect` | The cable is pulled in the middle of a write |
| `timeout` | The device stops answering |
| `corrupt-file` | A file is damaged |
| `transfer-error` | The device reports a write failure |
| `verification-failure` | The device refuses an image at the end |

```bash
cargo run -p rustodin-cli -- samples /tmp/firmware
cargo run -p rustodin-cli -- flash /tmp/firmware --simulate disconnect
```

In the application, turn it on in **Settings**. Its choices then appear in the options of the Flash page.

> [!WARNING]
> The simulator was written from the same notes as the engine. When both misunderstand something, the tests pass. A success here says nothing about a real device.

## A device on the USB bus

The simulator lives in memory, so it never reaches the drivers. On Linux, the `vhci-hcd` module can attach it to the USB bus, where the system treats it like a phone on a cable. These tests flash it through the bulk endpoints and through a serial port, pull the cable, and give up on answers.

```bash
sudo modprobe -a vhci-hcd usbserial
echo 04e8 685d | sudo tee /sys/bus/usb-serial/drivers/generic/new_id
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=sudo
cargo test -p rustodin-usb --lib emulated -- --ignored
cargo test -p rustodin-cli --test emulated -- --ignored
```

The second line gives the device a serial port, because the usual driver of Linux ignores Samsung devices in Download Mode.

They need root, refuse to start while a Samsung device is connected, and open only the device with the serial number of the simulator.

## The window

The interface tests run the real application without a screen, with the simulator behind it. They look for widgets by their accessible name, so they also fail when a control has none, and when a character is missing from the fonts.

With `RUSTODIN_SCREENSHOTS` set to a folder, they also save pictures. The ones in the README are made this way:

```bash
RUSTODIN_SCREENSHOTS=$PWD/screenshots cargo test -p rustodin-ui
```

This needs a graphics driver. `mesa-vulkan-drivers` provides one that works without a graphics card. Each CI run also keeps the pictures in its `screenshots` artifact.

## Fuzzing

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run package
```

| Target | Input |
| :--- | :--- |
| `package` | A whole firmware file, opened, checked and decompressed |
| `headers` | Boot, sparse, LZ4 and Verified Boot headers, and file names |
| `pit` | Partition tables |
| `replies` | Answers from the device and from ADB |

CI runs each one for a minute. If one fails, add the input as a normal test together with the fix.

## Testing with a device

Reading is safe and very useful: [how to do it](../compatibility/README.md). Writing is up to the owner of the device, never to a test.
