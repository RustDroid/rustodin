# Find the bootloader revision

The bootloader revision is a counter that only goes up. The device refuses firmware with a lower number than the one installed.

## Where it is

Take the version of the build, for example `S918BXXU3BWK5`. The revision is the **fifth character from the end**.

| Part | Example | Meaning |
|---|---|---|
| Model | `S918B` | SM-S918B |
| Region and type | `XXU` | Group of the firmware |
| Revision | `3` | Bootloader revision |
| Release | `BWK5` | Major version, year, month and build |

After 9 the counter continues with letters, so `A` comes after `9`.

## What to compare

```mermaid
flowchart TD
  a["Compare the revisions"] -->|firmware is higher| b["Accepted, and cannot be undone"]
  a -->|equal| c["Accepted"]
  a -->|firmware is lower| d["Refused by the device"]
```

Rustodin makes this comparison for you. When it does not know the installed version, the result is **Not verified** and the flash stays blocked.

There is no safe way around the counter. See [bootloader incompatible](bootloader-incompatible.md).
