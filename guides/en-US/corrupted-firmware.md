# Corrupted firmware

The file does not match its own checksum or cannot be read to the end. Rustodin blocks it, because writing it would leave a partition incomplete.

1. Compare the size of the file with the one shown where you got it.
2. Delete the file and download it again.
3. If it came in a ZIP or 7z, extract it again.
4. Copy it to an internal disk, not to a pen drive.
5. Analyze it once more.

## What each check says

| Check | Finds |
|---|---|
| MD5 of the package | Any change after the file was packed |
| LZ4 and image structure | Damage inside an image |
| SHA-256 in the Firmware page | Whether two copies are identical |

> [!WARNING]
> Never rename the file or remove the `.md5` ending to get past the check. The damage stays there.

If the error returns with a new download, test the memory and the disk of the computer.
