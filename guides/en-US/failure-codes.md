# Messages from the device

When a write fails, the device sends a code and often shows a message on its screen. Both help to find the cause.

| Code | Name | Usual meaning |
|---|---|---|
| -7 | Ext4 | The file system image was refused |
| -6 | Size | The image does not fit the partition |
| -5 | Auth | The signature was refused |
| -4 | Write | The storage did not accept the write |
| -3 | Erase | The storage could not be erased |
| -2 | WP | The partition is write-protected |

These names come from public research on the protocol, not from Samsung.

## Messages on the screen

- **SW REV CHECK FAIL:** the bootloader of the firmware is older. See [downgrades](bootloader-incompatible.md).
- **Only official released binaries are allowed:** the image is not signed by Samsung, or the device does not allow changes.
- **Secure check fail:** the signature does not match the device.
- **Blocked by FRP or account lock:** the device is linked to a Google account. Sign in with that account.
- **KG or MDM lock:** the device is managed by a company or an operator. Only they can release it.

> [!NOTE]
> These locks protect the owner. Rustodin explains them, but does not remove them.
