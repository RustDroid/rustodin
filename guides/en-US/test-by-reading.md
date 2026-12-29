# Test your device by reading only

This test shows whether Rustodin can talk to your device. Every step only reads: nothing is written and no data is erased.

> [!NOTE]
> Rustodin was tried on a single real device so far. Every result helps, an error included.

## Before you begin

- Use a cable that carries data, connected straight to the computer.
- On Windows, install the [Samsung USB driver](driver.md).
- Close Odin, Smart Switch and similar programs.
- Keep the battery above 50%.

## With Android running

1. Turn on [USB debugging](usb-debugging.md) and connect the cable.
2. Open the **Device** page. If Rustodin asks for ADB, press **Download ADB**.
3. Authorize the computer on the screen of the device.
4. Compare the model, the version and the CSC with **Settings > About phone**.

## In Download Mode

1. Press **Restart > Download Mode**. You can also [enter with the buttons](download-mode.md).
2. If a warning screen appears, press Volume Up to continue.
3. Open the **Device** page. Rustodin asks the device for its model once, by itself, so the model should appear there. Some devices do not answer. In that case, press **Ask Download Mode** before the next step.
4. In the **PIT** tab, press **Read from the device**. The list should have names such as BOOT and RECOVERY.
5. To leave, hold Volume Down and Power for more than seven seconds.

## Tell the result

On the **Device** page, press **Support report** and save the file before you close the program. It has no serial number and no IMEI. Read it before you send it, and say at which step it stopped if something failed.

> [!CAUTION]
> Do not press **Start** in this test. Flashing real devices is experimental and off by default.
