# CSC or HOME_CSC

Both files install the region and operator settings. The difference is what happens to your data.

```mermaid
flowchart TD
  q["Do you want to keep the data?"] -->|yes| home["Use HOME_CSC"]
  q -->|no| csc["Use CSC"]
  home --> r1["Keeps apps and files in most cases"]
  csc --> r2["Erases the whole device"]
```

- **HOME_CSC** is for updating the same region and keeping apps and files.
- **CSC** is for a clean installation, a change of region or a device with problems.

When both are in the folder, Rustodin chooses HOME_CSC and keeps the other one as an alternative. You can switch in the slot menu.

> [!WARNING]
> HOME_CSC is not a guarantee. A change of region, a version jump or an earlier problem can still end in a reset. [Back up](backup.md) in every case.
