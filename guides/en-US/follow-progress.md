# Follow the progress

While a flash runs, the window shows what is being written and how long is left. The log on the left keeps every step.

- **STATUS** shows the current stage.
- **PROGRESS** shows the percentage of the whole operation.
- **TIME** shows the elapsed time and an estimate of the rest.
- The panel shows the partition, the speed and a small graph.

## The stages

```mermaid
flowchart LR
  v["Checking"] --> p["Preparing"]
  p --> f["Writing"]
  f --> c["Confirming"]
  c --> d["Done"]
```

1. **Checking** reads the files. Cancelling is safe here.
2. **Preparing** compares each image with the partition table of the device.
3. **Writing** sends the images. There is no cancel button, on purpose.
4. **Confirming** closes the session and restarts the device if that option is on.

The speed drops on small partitions and at the end of the large ones, when the device is saving what it received. This is normal.

> [!CAUTION]
> Do not close the program, unplug the cable or let the computer sleep during the write.
