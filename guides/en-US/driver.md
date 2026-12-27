# Driver problems

The driver is what lets a program reach the device. Each system handles it differently.

## Windows

1. Disconnect the device.
2. Install the official [Samsung USB driver](https://developer.samsung.com/android-usb-driver).
3. Restart the computer.
4. Connect the device in Download Mode and wait for it to be recognized.

In Device Manager, the device should appear as a Samsung modem or as a COM port. If a tool such as Zadig replaced the driver, remove that device together with its driver and install the official one.

## Linux

1. Copy the rule from the package to the udev folder. The DEB and RPM packages do this for you.
2. Reload the rules with `sudo udevadm control --reload`.
3. Disconnect and connect the cable again.

## macOS

There is no driver to install. If the access fails, close programs such as Smart Switch and Android File Transfer.

> [!TIP]
> Do not run Rustodin as administrator to solve a permission problem. The correct rule or driver solves it.
