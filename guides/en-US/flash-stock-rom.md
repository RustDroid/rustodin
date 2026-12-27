# Install official firmware step by step

This is the complete path, from the first check to the first start. Do not skip the analysis.

> [!WARNING]
> Writing to physical devices is experimental in Rustodin and is off by default. It has not been validated on real hardware. Use the simulator to learn the steps.

```mermaid
flowchart TD
  prep["Back up and charge"] --> id["Identify the device"]
  id --> load["Load the firmware"]
  load --> an["Analyze"]
  an -->|blocked| stop["Stop and read the reason"]
  an -->|allowed| dry["Simulate"]
  dry --> go["Start"]
  go --> first["Wait for the first start"]
```

1. [Back up](backup.md) and charge the device to at least 50%.
2. Connect with [USB debugging](usb-debugging.md) and wait for the model to appear.
3. Drag the firmware folder into the window. Each file goes to its slot.
4. Choose between [CSC and HOME_CSC](csc-home-csc.md).
5. Press **Analyze** and read every point that is not green.
6. Restart into [Download Mode](download-mode.md).
7. Press **Simulate**. It reads the partition table and writes nothing.
8. Press **Start** and confirm the summary.
9. Do not touch the cable until PASS or FAIL appears.

The first start after a flash can take several minutes. See [after the installation](after-install.md).
