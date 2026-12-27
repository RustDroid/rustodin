# Turn on USB debugging

USB debugging lets a computer you approve talk to Android. Rustodin uses it to identify the device and to restart it.

1. Open **Settings > About phone > Software information**.
2. Tap **Build number** seven times and enter your PIN.
3. Go back to **Settings** and open **Developer options**.
4. Turn on **USB debugging**.
5. Connect the cable and unlock the screen.
6. Read the message about the computer and tap **Allow**.

## If the message does not appear

- Unlock the screen and reconnect the cable.
- Choose file transfer in the USB notification.
- In Developer options, use **Revoke USB debugging authorizations** and try again.
- Check that the cable carries data. Many only charge.

Rustodin talks to the ADB server that is part of Android platform-tools. It starts the server only when you ask for it.

> [!TIP]
> Turn USB debugging off again when you finish. Never approve a computer you do not control.
