# Use BL, AP, CP and CSC

Each file has its own slot. Rustodin looks inside the file to find the right one, so the name matters less than in other tools.

| Slot | Contents | Required |
|---|---|---|
| BL | Bootloader and its settings | For a complete installation |
| AP | Android, kernel and recovery | For a complete installation |
| CP | Modem | Only on devices that have one |
| CSC | Region and operator. Erases data | One of the two CSC files |
| CSC | HOME_CSC, the variant that keeps data | One of the two CSC files |
| USERDATA | Initial data. Erases data | Almost never |

## How to load

- Drag the files, the folder or the ZIP into the window.
- Or press the button of the slot and choose the file.

> [!TIP]
> Use the four files of the same package. Mixing versions is a common reason for a device that does not start.

Below the slots you see which device each file was made for. If it is for [another device](model-mismatch.md), it is not loaded.

Rustodin warns you when the versions differ, when a file is in the wrong slot and when something is missing.
