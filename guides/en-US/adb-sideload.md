# Install a package with ADB Sideload

With ADB Sideload, the recovery of the device installs a `.zip` file that stays on the computer. It is used for official updates in `.zip`, systems from other projects and add-ons.

Do not confuse it with Odin firmware, which comes in BL, AP, CP and CSC files and uses Download Mode. That goes in the **Flash** page.

## What each recovery accepts

- The original recovery of Samsung only installs packages signed by Samsung, for the exact model.
- A custom recovery, such as TWRP, accepts packages from other projects. See [the requirements](recovery-compatibility.md).

The recovery is the one that checks the signature. Rustodin does not change or bypass that.

## Step by step

1. Make a [backup](backup.md) and charge the battery above 50%.
2. Connect the device with [USB debugging](usb-debugging.md) on, or already in the recovery. In a custom recovery, the menu or its ADB Sideload screen will do.
3. Open the **Sideload** page and choose the file.
4. Check the file and the device, and confirm once.

If the package says inside that it is for [another device](model-mismatch.md), Rustodin does not accept it.

The rest is automatic: Rustodin restarts the device into the sideload, sends the package and saves the logs.

If the recovery shows a menu, use the volume buttons to choose **Apply update from ADB** and the power button to confirm. Rustodin waits for five minutes.

> [!WARNING]
> Do not disconnect the cable or restart the device during the installation.

## If the device is in the recovery and is not recognized

Rustodin talks to the recovery through ADB, a program from Google. The **Sideload** page says what is missing.

- **ADB is missing on this computer**: press **Download ADB**. It is needed only once.
- **Waiting for ADB to see the device**: wait a few seconds and reconnect the cable. Close programs that use the device, such as Smart Switch.
- **Android without USB debugging**, with the recovery open: choose **Apply update from ADB** in its menu. In TWRP and OrangeFox, it is ADB Sideload.

On Windows, the recovery may need a driver that Android does not need. If the device has a yellow mark in Device Manager, install the [ADB driver from Google](https://developer.android.com/studio/run/win-usb) for it, with **Update driver** and **Browse my computer**.

## How to know if it worked

The sideload does not report the result: the recovery says goodbye in the same way when the installation fails. Rustodin looks for the answer in the log of the recovery.

- **PASS**: the log says that the installation worked.
- **SENT**: the package was sent, but only the screen of the device shows the result.
- **FAIL**: the log says that it failed, or the connection ended in the middle.

## The installation logs

They are in the `logs` folder, each installation in a folder of its own, without the serial number. You can turn this off in the **Sideload** page.

The original recovery of Samsung does not let its logs be copied. In that case, only the log of Rustodin is saved.

## Why it turns off in Download Mode

Download Mode is part of the bootloader, and ADB does not exist in it. Rustodin turns the sideload off while the device is like that, so that the two do not get in each other's way.
