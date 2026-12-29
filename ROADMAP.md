# Roadmap

There are no dates. An item is finished when it works and its tests pass in CI. The [README](README.md#%EF%B8%8F-roadmap) has the summary.

## Next: hardware validation

Nothing else matters as much. Until it is done, flashing stays experimental and off by default.

1. **Reading.** Detect Download Mode, open the session and read the partition table on devices of different generations and on each system.
2. **Small writes.** Flash the same official recovery that is already installed, on a device that its owner can afford to lose. A recovery and a vbmeta image worked on [one device](COMPATIBILITY.md#tested-devices).
3. **Complete firmware.** Flash the same official release that is installed. The latest official firmware worked on [one device](COMPATIBILITY.md#tested-devices).
4. **Publish.** Each result goes to [COMPATIBILITY.md](COMPATIBILITY.md) with its log.

[How to help](docs/compatibility/README.md)

## Later

| Item | Why it is not here yet |
| :--- | :--- |
| Flashing several devices at once | Needs hardware validation of one |
| LZ4 streams sent without decompressing | The protocol variant is not well documented. It would be faster on devices that support it |
| Update check on request | Useful once versions come out regularly. It will never run on its own |
| Signed Windows program, notarized macOS app | Certificates cost money. The process is in [release.md](docs/development/release.md) |
| Package in the AUR | Needs a version published for Linux and an account that maintains it |
| Other languages | Copy `locales/en-US` and `guides/en-US` |

## Never

- Bypassing FRP, Knox, KG, RMM, Secure Boot, signatures or administrator locks.
- Repartitioning, erasing NAND or changing the region without documentation that can be verified.
- Telemetry.
- Starting a flash without a confirmation by the user.
