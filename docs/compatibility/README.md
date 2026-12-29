# Testing a device

Only [one physical device](../../COMPATIBILITY.md#tested-devices) was tested so far, so every report counts. Steps 1 to 4 **only read**. They do not change the device.

> [!NOTE]
> Reports and exports leave out serial numbers and IMEIs. Read them before you publish, all the same.

## Read-only steps

The program has the same steps in its guides, as **Test your device by reading only**.

1. **Android.** Turn on USB debugging, connect the device and open the **Device** page. Compare the model, the version and the CSC with **Settings > About phone**.
2. **Download Mode.** Press **Restart > Download Mode** in the device tools. The device should appear as connected.
3. **Identification.** Rustodin asks for the model once, by itself. Note what the **Device** page shows, or that the device did not answer.
4. **Partition table.** In the **PIT** tab, press **Read from the device**. The list should have familiar names such as BOOT and RECOVERY.
5. Leave Download Mode by holding Volume Down and the power button.

The command line does the same:

```bash
rustodin-cli devices
rustodin-cli pit --output device.pit
rustodin-cli report report.txt
```

Then fill in the [device report](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml) and attach the support report. A failure is as useful as a success.

## Writing

> [!CAUTION]
> Rustodin flashed official firmware on a single physical device so far. It may leave the device unable to start. Do it only with a device you can lose, with its complete official firmware and Odin or Smart Switch at hand.

If you decide to do it, start with the release that is already installed, run the dry run first, and publish the complete log whatever the result is.
