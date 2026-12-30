# Installing on Windows

Windows 10 or 11, x86-64 or ARM64.

## Install

| Package | For |
| :--- | :--- |
| `Rustodin-setup-x64.exe`, `Rustodin-setup-arm64.exe` | Most people. Installs for the current user, without administrator rights |
| `Rustodin-portable-windows-x64.zip`, `…-arm64.zip` | A USB stick or a repair bench. Settings and logs stay in the `rustodin-data` folder next to the program |

The programs are not signed yet, so SmartScreen shows a warning. Compare the SHA-256 with `SHA256SUMS.txt` before you choose **More info** and **Run anyway**:

```powershell
Get-FileHash .\Rustodin-setup-x64.exe -Algorithm SHA256
```

To install without any window, for many computers:

```powershell
.\Rustodin-setup-x64.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER
```

## Driver

1. Install the [Samsung USB driver](https://developer.samsung.com/android-usb-driver).
2. Restart the computer.
3. Connect the device in Download Mode. Device Manager should show a Samsung modem or a COM port.

| Driver on the device | Rustodin |
| :--- | :--- |
| Samsung's official driver | Uses the COM port. Experimental: a COM port cannot send the empty packets that some bootloaders may expect |
| WinUSB, installed with Zadig for Heimdall | Uses direct access. Odin stops recognizing the device until Samsung's driver is back |

Do not replace the driver just for Rustodin.

## ADB

To read the model, to restart into Download Mode and to send packages to the recovery, Rustodin needs ADB, from Google's [platform tools](https://developer.android.com/tools/releases/platform-tools). The **Download ADB** button on the Device and Sideload pages gets it for you. An existing one is found in the `PATH`, in `ANDROID_HOME` or in the default folder of Android Studio. Everything else works without it.

## Remove

Use **Settings > Apps**. Settings, history and logs are in `%APPDATA%\rustodin`, and are not removed.
