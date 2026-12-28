# Installing on Linux

x86-64 or ARM64, X11 or Wayland, with OpenGL.

## Install

| Package | Command |
| :--- | :--- |
| Debian, Ubuntu, Mint | `sudo apt install ./rustodin_*.deb` |
| Fedora | `sudo dnf install ./rustodin-*.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./rustodin-*.rpm` |
| Arch, CachyOS, EndeavourOS, Manjaro | `sudo pacman -U ./rustodin-*.pkg.tar.zst` |
| Others | `chmod +x Rustodin-*.AppImage`, then run it |

The `.tar.gz` holds only the programs, the udev rule and the menu entry.

Packages are built on Ubuntu 22.04, so they need glibc 2.35 or newer. The one for Arch is built on the current Arch, for x86-64 only.

On Arch it can also be built from the source, on any processor:

```bash
git clone https://github.com/RustDroid/rustodin.git
cd rustodin/packaging/arch
makepkg -si
```

It is not in the AUR.

## Access to the device

Without the udev rule, only root can open the device. The DEB, the RPM and the package for Arch install it. For the AppImage or the archive, do it once:

```bash
sudo cp 60-rustodin.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

The file is in the archive and in [`packaging/linux`](../../packaging/linux/60-rustodin.rules). Disconnect and connect the cable afterwards.

The rule gives access to whoever is using the computer, through `uaccess`. Over SSH or on systems without logind, replace `TAG+="uaccess"` with `GROUP="plugdev", MODE="0660"` and join that group.

> [!CAUTION]
> Do not run Rustodin with `sudo`. It does not need it, and the files it creates would belong to root.

## Notes

- ModemManager can send commands to a device in Download Mode. The rule tells it not to.
- File dialogs use the desktop portal. Install `xdg-desktop-portal` and the one of your desktop if they do not open.
- ADB is in the `adb` or `android-tools` package. It is needed to read the model in Android, to restart the device and for ADB Sideload. On x86-64, the **Download ADB** button on the Device page gets it from Google instead.
- The AppImage asks once whether to add itself to the applications menu. On Wayland, the window has the right icon only with that entry. **Settings** removes it.
