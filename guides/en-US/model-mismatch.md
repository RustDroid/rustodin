# The model does not match

The firmware was made for another device. Rustodin blocks it, because the bootloader and the partitions can be different even when the commercial name is the same.

- Compare the two codes in the report character by character.
- Get the package for the model of your device.
- If the device information looks wrong, check the [model](check-model.md) on the label.

## When the file is not even loaded

Rustodin looks inside the file for the codename of the device it was made for, such as `r8q` or `r9q`. This works for recovery, vbmeta, official firmware and packages for ADB Sideload.

- **The file names another device inside:** it is not loaded, and there is no way to force it. Download the file for the codename of your device.
- **Only the name of the file is about another device:** Rustodin asks before it is loaded. The name is a hint, not a proof.
- **Nothing says which device it is for:** the file is loaded with a warning. Many vbmeta files are like this. Check the page it came from.

This needs a connected device that says its model or its codename. If it is connected later, the analysis makes the comparison and blocks the flash.

## When the device says another model

- The motherboard may have been replaced.
- The system may have been changed.
- The device may be a copy.

In these cases, trust what Download Mode shows and look for a technician if it does not agree with the label.

## If you are sure that the firmware fits

Rustodin offers **Flash anyway** only when the firmware looks official and is intact:

- every package has a matching MD5 and a Samsung version in its name;
- the images that start the device have Samsung's signature block;
- the model or the bootloader revision is the only problem.

It then shows the risks and asks for several confirmations. A damaged file, an older bootloader or an image without a partition stays blocked, with no exception.

> [!CAUTION]
> Firmware for another model can leave the device unable to turn on ever again. Rustodin does not check Samsung's signature. The bootloader of the device decides.
