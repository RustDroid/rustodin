# Installing on macOS

macOS 11 or newer, with Apple Silicon or Intel.

## Install

1. Open `Rustodin-macos-arm64.dmg` on Apple Silicon, or `Rustodin-macos-x86_64.dmg` on Intel.
2. Drag Rustodin to Applications.
3. Open it. macOS refuses the first time, because the app is not notarized yet.
4. Open **System Settings > Privacy & Security**, find the message about Rustodin and choose **Open Anyway**.

Before step 4, compare the SHA-256 with `SHA256SUMS.txt`:

```bash
shasum -a 256 Rustodin-macos-arm64.dmg
```

macOS 14 and older also accept a click with the Control key, followed by **Open**.

## Access to the device

macOS needs no driver. If the device is not found:

- On Apple Silicon laptops, macOS asks whether to allow a new accessory. Choose **Allow**.
- Use a direct port or a cable that carries data. Some adapters do not.
- Close Android File Transfer and Smart Switch.

Another program that already uses the interface, such as a serial driver, can keep Rustodin from opening it. This was not tested with a physical device yet. A [report](https://github.com/xiaowin9556/rustodin/issues/new?template=device_compatibility.yml) helps.

## ADB

The **Download ADB** button on the Device page, `brew install android-platform-tools`, or Google's [platform tools](https://developer.android.com/tools/releases/platform-tools). It is needed only to read the model and to restart the device.
