# The device does not start

A device that shows the logo and restarts over and over is in a loop. In most cases it can still be recovered while Download Mode works.

```mermaid
flowchart TD
  a["Wait fifteen minutes"] --> b["Does Recovery open?"]
  b -->|yes| c["Clear the cache and restart"]
  b -->|no| d["Does Download Mode open?"]
  d -->|yes| e["Install the complete firmware"]
  d -->|no| f["Look for a service center"]
```

1. Wait. The first start after a flash can take fifteen minutes.
2. Force a restart by holding Volume Down and Power for more than seven seconds.
3. Open [Recovery](recovery-mode.md) and clear the cache partition.
4. If it continues, install the complete set of files of the same version.
5. As a last option, erase the data in Recovery. Everything on the device is lost.

> [!WARNING]
> Do not try different firmware at random. Each attempt can raise the bootloader revision and reduce your options.
