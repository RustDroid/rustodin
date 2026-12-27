# Check compatibility

Press **Analyze** after loading the files. Rustodin compares the firmware with the device and explains each result.

| Result | Meaning |
|---|---|
| 🟢 COMPATIBLE | No known incompatibility was found |
| 🟡 ATTENTION | It can proceed, but there is something to read first |
| 🔴 INCOMPATIBLE | Blocked, because it could damage the device |
| ⚪ NOT VERIFIED | Essential information is missing. This does not mean safe |

## How to turn "not verified" into an answer

- Connect the device with ADB before going into Download Mode.
- Read the partition table with **PIT > Read from the device**.
- Load the complete set of files instead of a single one.

## What the analysis cannot know

- Whether the signature of the images is valid. The bootloader decides that during the write.
- Whether the hardware has a defect.
- Whether the operator blocked the device.

Green is the best answer a program can give before writing. It is not a promise that nothing will fail.
