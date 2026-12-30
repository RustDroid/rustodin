# Protocol and formats

What Rustodin knows about Samsung's Download Mode, and how sure it is. Samsung publishes no specification. Everything here comes from public projects that studied the protocol, compared with each other.

**Confidence**

| Mark | Meaning |
| :---: | :--- |
| 🟢 | Two or more independent sources agree |
| 🟡 | One source, or the sources disagree |
| 🔴 | Known to exist, not understood well enough to use |

> [!IMPORTANT]
> The implementation passes its tests against the simulator in this repository, which was written from the same notes. That shows the two sides are consistent. It does not show that real devices agree. Two have done it so far, an `SM-A015M` and an `SM-G781B`, with [their official firmware](COMPATIBILITY.md#tested-devices). The first one also took a recovery and a vbmeta image.

**Sources**

- [Heimdall](https://github.com/Benjamin-Dobell/Heimdall) (MIT), C++, last commit in March 2021
- [samsung-docs](https://github.com/Samsung-Loki/samsung-docs) (MPL-2.0), written notes
- [Thor](https://github.com/Samsung-Loki/Thor) (MPL-2.0), C#
- [SharpOdinClient](https://github.com/Alephgsm/SharpOdinClient) (GPL-3.0), C#, only for the order of `DVIF` and the handshake, and for the notes on newer devices
- [Brokkr](https://github.com/Gabriel2392/brokkr-flash) (GPL-3.0) and [odin4](https://github.com/Llucs/odin4) (Apache-2.0), C++, only for the partition they choose when a table repeats a file name

They were read to learn facts about the protocol. No code was copied.

## USB

| Fact | Value | |
| :--- | :--- | :---: |
| Vendor | `04E8` | 🟢 |
| Products in Download Mode | `6601`, `685D`, `68C3` | 🟢 |
| Interface | CDC data class (`0A`) with one bulk endpoint in each direction | 🟢 |
| Linux | The `cdc_acm` driver has to be detached first | 🟢 |
| Windows | Samsung's driver exposes a COM port. Direct access needs WinUSB | 🟢 |

The COM port cannot send zero-length packets, which some bootloaders are reported to expect. This makes flashing over a COM port doubly experimental. 🟡

## Messages

The computer sends control packets of 1024 bytes: little-endian 32-bit words, padded with zeros. The first word is the command and the second is the action. The device answers with 8 bytes, `[command][value]`.

An answer whose command is `FFFFFFFF`, or `FF` on some bootloaders, is a failure. The value is then a signed code: 🟡

| Code | Meaning | In Rustodin |
| ---: | :--- | :--- |
| -7 | Ext4 image refused | [`FLASH-001`](ERRORS.md#flash-001) |
| -6 | Wrong size | [`FLASH-004`](ERRORS.md#flash-004) |
| -5 | Authentication: signature or revision refused | [`FLASH-003`](ERRORS.md#flash-003) |
| -4 | Write failed | [`FLASH-002`](ERRORS.md#flash-002) |
| -3 | Erase failed | [`FLASH-002`](ERRORS.md#flash-002) |
| -2 | Write protected | [`FLASH-001`](ERRORS.md#flash-001) |

The original value is always shown next to the explanation.

### Handshake

The computer sends the four bytes `ODIN` and the device answers `LOKE`. 🟢 It works once for each visit to Download Mode, so Rustodin keeps the session open between reading the partition table and flashing. 🟡

Before the handshake, `DVIF` makes newer bootloaders describe themselves as `@#KEY=value;…@#`, with the model, the version and unique identifiers. 🟡 The question only reads. The examples of SharpOdinClient always send it right after connecting, before `ODIN`.

This is the only way to learn the model in Download Mode, because the USB descriptors do not have it. Rustodin sends the question once, when a device enters Download Mode, and never after a handshake. It masks the identifiers. A device that does not answer stays without a model, and the setting **Ask for the model in Download Mode** turns the question off.

### Session, command `64`

| Action | Purpose | | Used |
| ---: | :--- | :---: | :---: |
| `00` | Begin. The high half of the answer is the protocol version. Bit `8000` announces LZ4 support | 🟢 | Yes |
| `02` | Total number of bytes. Rustodin sends 64 bits; Heimdall sends 32 | 🟡 | Yes |
| `05` | Size of a part. Sent only if the answer to `00` was not zero | 🟢 | Yes |
| `01` | Reset the flash counter | 🟡 | No |
| `07` | Erase user data | 🟡 | No |
| `08` | T Flash, or change the region, depending on the source | 🔴 | No |
| `09` | Change the region | 🔴 | No |

| Device | Part | Parts in a sequence |
| :--- | ---: | ---: |
| Answered zero | 128 KiB, fixed | 800 (Heimdall, samsung-docs) or 240 (Thor) 🟡 |
| Answered another value | 1 MiB, requested | 30 🟢 |

**Version 4 and newer.** The [notes of SharpOdinClient](https://github.com/Alephgsm/SharpOdinClient#known-limitations) say that these devices want an authentication, command `69`, before a flash, and that `super.img` fails on some devices with Android 15 and 16. 🔴 No public source describes the authentication, so Rustodin only reads from them. A flash stops with [`DEV-008`](ERRORS.md#dev-008) before anything is written.

### Partition table, command `65`

Action `01` returns the size. Action `02` with an index returns each block of 500 bytes. After the last one the device sends a zero-length packet. Action `03` ends the reading. 🟢

Writing a partition table is possible in the protocol. Rustodin does not implement it.

### Files, command `66`

1. Action `00` announces a file.
2. Action `02` announces a sequence with its size, rounded up to whole parts.
3. The parts follow, the last one padded with zeros. The device answers each one with its index.
4. Action `03` ends the sequence and names the destination:

| Destination | Words after the action | |
| :--- | :--- | :---: |
| Application processor | `0`, bytes, `0`, device type, partition id, last | 🟢 |
| Modem | `1`, bytes, `0`, device type, last | 🟢 |

"Bytes" is the real amount without padding, and "last" is 1 in the final sequence. Between these steps the computer sends zero-length packets and ignores whether they fail, as Heimdall does. 🟡

There are other actions for LZ4 streams. The sources describe them in part. 🔴 Rustodin always decompresses on the computer, which also lets it check every image before writing.

### End, command `67`

| Action | Purpose | | Used |
| ---: | :--- | :---: | :---: |
| `00` | End the session | 🟢 | Yes |
| `01` | Restart | 🟢 | Yes, after a success |
| `02` | Restart into Download Mode | 🟡 | No |
| `03` | Turn off | 🟡 | No |

### Failures while writing

If a part fails, Rustodin stops. Heimdall tries again, but continues from the current position in the file, so what it sends the second time is not what failed. Without documentation on how the device recovers, repeating is a guess, and a guess is not acceptable in the middle of a write.

## PIT

The partition information table starts with the number `12349876`. A header of 28 bytes holds the number of entries, two names and, in newer tables, the number of logical units. Each entry has 132 bytes: 🟢

| Offset | Field |
| ---: | :--- |
| 0 | Processor: application or modem |
| 4 | Storage type |
| 8 | Partition id |
| 12, 16 | Attributes |
| 20 | Block size, or first block in newer tables |
| 24 | Number of blocks |
| 28, 32 | File offset and size, usually zero. On UFS, the offset is the number of the storage area (LUN) |
| 36 | Partition name, 32 bytes |
| 68 | File name, 32 bytes |
| 100 | FOTA name, 32 bytes |

The size of a block depends on the storage and is not in the table. That is why Rustodin shows a maximum, not a size, and uses it only to reject images that cannot fit. 🟡

An image goes to the entry whose file name matches, without the `.lz4` suffix. Rustodin never guesses a destination.

Some tables give one file name to a partition and to its backup, such as `ABOOT` and `ABOOTBAK`. The image goes only to the main one, when the name of every other is the same plus `BAK` and the identifiers differ. Thor takes the first entry with the name, and on an SM-A015M with its official firmware, all ten main partitions had the version of that firmware and no backup did. 🟡

Other tables repeat the partition itself. The one of an SM-G781B has `XBL` and `XBL_CONFIG` twice, with the same name, file, first block and size, in the areas 1 and 2, which are the two boot areas of UFS. The identifiers are 38 and 39 in the first, 40 and 41 in the second. The image goes only to the first: Thor, [Brokkr](https://github.com/Gabriel2392/brokkr-flash) and [odin4](https://github.com/Llucs/odin4) take the first entry too, and a [published list](https://romprovider.com/samsung-galaxy-s20-fe-qcom-partition-table/) of the partitions of this model shows `xbl` in the first area. SharpOdinClient writes both. This was not tried on a device yet, and what Odin does is not known. 🟡

Any other repeated name has no destination.

## Packages

| Format | How it is recognized |
| :--- | :--- |
| `.tar` | `ustar` at offset 257 |
| `.tar.md5` | A TAR followed by one line: 32 hexadecimal digits, two spaces, the file name |
| `.zip` | `PK\3\4`. Rustodin extracts the packages inside |
| LZ4 | Frame magic `184D2204` |
| Android sparse | Magic `ED26FF3A` |
| Boot image | `ANDROID!` or `VNDRBOOT` |

The MD5 line covers the TAR before it. It shows that the file arrived whole. It is not a signature.

Metadata comes, in this order, from the Verified Boot properties at the end of an image, from the header of the boot image, from Samsung's `SignerVer02` block, and from the file name.

### Version strings

`S918BXXU3BWK5` is read from the end, because the length of the model varies: 🟡

| Part | Example | Meaning |
| :--- | :--- | :--- |
| Last | `5` | Build of the month |
| | `K` | Month, `A` to `L` |
| | `W` | Year, `R` is 2018 |
| | `B` | Major version |
| | `3` | Bootloader revision, `1` to `9`, then `A`, `B`… |
| | `U` | Type of update |
| | `XX` | Region group |
| First | `S918B` | Model |

A device refuses a bootloader with a smaller revision than the one it has. The device counts the revision in fuses that cannot be reset. 🟢

## ADB

The ADB server listens on `127.0.0.1:5037`. Rustodin uses its [documented](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/docs/dev/services.md) services: `host:version`, `host:devices-l`, `host:transport:`, `shell:` with `getprop`, `dumpsys battery` and `df`, `reboot:` and `sideload-host:`. ADB does not exist in Download Mode, and Download Mode commands do not exist in Android. 🟢

### Sideload

`sideload-host:<size>:65536` asks the recovery to install a package that stays on the computer. The recovery sends the number of a block as eight decimal digits, and the computer answers with that block. It reads in any order, and usually more than once. [`adb` does the same](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/client/commandline.cpp). 🟢

`DONEDONE` ends the transfer. [The recovery sends it whatever the result is](https://android.googlesource.com/platform/bootable/recovery/+/refs/heads/main/minadbd/minadbd_services.cpp), so it does not mean that the installation worked. Rustodin looks for the result in the log of the recovery, and says **SENT** when it cannot find it. 🟢

| Way into the sideload | When |
| :--- | :--- |
| `reboot:sideload` | Android 10 or newer. Older versions refuse without root |
| `reboot:recovery` | Older versions. The user chooses **Apply update from ADB** in the menu |
| `twrp sideload` in `shell:` | TWRP and the recoveries made from it, which [document the command](https://twrp.me/faq/openrecoveryscript.html). They are recognized by `ro.twrp.version` or by the `twrp` program, because OrangeFox does not have the property |

On the USB bus, a recovery is not always `04E8:68xx`. Many use the numbers of Google, `18D1:D001`. The OrangeFox of the `r8q` is `04E8:6860` in its menu and `04E8:D001` in the sideload, according to its own `init` files. So any device of Samsung with an ADB interface (class `FF`, subclass `42`, protocol `01`) counts, and also one with the numbers of Google that says it was made by Samsung. 🟢

The logs are `/tmp/recovery.log` and the files that the recovery leaves in `/cache/recovery` or `/data/cache/recovery`. The recovery of Samsung has no `shell:` service, so its logs cannot be copied. 🟡

## Not implemented, on purpose

Repartitioning, erasing NAND, changing the region, resetting the flash counter, T Flash and the commands that manage locks. They are destructive, poorly documented, or change protections that Rustodin does not touch.

Corrections with evidence are welcome. Open an issue with the source, the model and the bytes, without identifiers.
