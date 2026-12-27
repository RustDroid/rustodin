# Understand the risk of losing data

Assume that any flash can erase the device. The table shows what is expected, not what is guaranteed.

| Action | Data |
|---|---|
| Flash with HOME_CSC | Normally kept |
| Flash with CSC | Erased |
| Flash with USERDATA | Erased |
| Factory reset in Recovery | Erased |
| Unlock the bootloader | Erased |
| Interrupted flash | Unknown |

## Why recovery is not possible

The storage is encrypted with a key that lives inside the device. When the system is reset, the key is destroyed. No program can read the old data after that.

Rustodin shows a data warning in the report whenever a selected file erases the device.

Make your [backup](backup.md) before connecting the cable.
