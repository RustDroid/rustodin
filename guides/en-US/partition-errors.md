# Partition errors

The partition table, called PIT, says where each image goes. An error here means the firmware and the table do not agree.

- **No partition for an image:** the firmware is from another model or another storage size.
- **Image too large:** the space in the table is smaller than the image.
- **Unreadable table:** the connection failed or the device answered something unexpected.

## What to do

1. Check the [model](check-model.md) and the storage size of the device.
2. Read the table again in the **PIT** tab.
3. Compare it with the table that comes in the CSC file.
4. Export the table and the log if you need help.

Rustodin only reads the table. It does not write a new one and does not repartition, because a mistake there is much harder to undo.
