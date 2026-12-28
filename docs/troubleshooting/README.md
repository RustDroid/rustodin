# Troubleshooting

Every error in Rustodin has a code. Look for it in [ERRORS.md](../../ERRORS.md), or press **Open guide** in the error itself.

| Problem | Guide |
| :--- | :--- |
| The device is not detected | [Device not detected](../../guides/en-US/device-not-detected.md) |
| Driver or permission errors | [Driver problems](../../guides/en-US/driver.md) |
| The connection drops | [The connection dropped](../../guides/en-US/usb-disconnected.md) |
| The file is refused | [Damaged firmware](../../guides/en-US/corrupted-firmware.md) |
| The model does not match | [Wrong model](../../guides/en-US/model-mismatch.md) |
| The bootloader refuses the firmware | [Incompatible bootloader](../../guides/en-US/bootloader-incompatible.md) |
| The flash failed | [After a failure](../../guides/en-US/failed-install.md) |
| The device does not start | [Device does not start](../../guides/en-US/device-not-booting.md) |
| The package does not install by sideload | [ADB Sideload](../../guides/en-US/adb-sideload.md) |
| The device stays in Download Mode | [Stuck in Download Mode](../../guides/en-US/stuck-in-download-mode.md) |

[All guides](../../guides/README.md), in English and Portuguese.

## The program itself

| Problem | What to do |
| :--- | :--- |
| The window does not open on Linux | Run `rustodin` in a terminal and read the message. It needs OpenGL. In a virtual machine, turn on 3D acceleration, or try `LIBGL_ALWAYS_SOFTWARE=1 rustodin` |
| The window is slow, black or does not open on Windows | Update the graphics driver. Rustodin draws with DirectX 12 and falls back to OpenGL. To try OpenGL first, set the variable `RUSTODIN_RENDERER` to `opengl` |
| The window has a generic icon on Linux | Only with the AppImage on Wayland. Choose **Settings > Add to the menu** and open Rustodin again |
| File dialogs do not open on Linux | Install `xdg-desktop-portal` and the one of your desktop. Dropping files on the window works without it |
| Text is too small or too large | **Settings > Size**, or Ctrl and + or − |
| Settings are damaged | Rustodin starts with the default ones and keeps the damaged file as `settings.damaged.json` |

## Asking for help

1. In the **Device** page, choose **Support report**. It has the versions, the last error and the log, without serial numbers.
2. Read it.
3. Open a [bug report](https://github.com/RustDroid/rustodin/issues/new?template=bug_report.yml) and attach it.
