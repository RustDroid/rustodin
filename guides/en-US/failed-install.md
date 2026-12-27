# Recognize a failed installation

FAIL appears in red, together with an error code and the known state of the device. Read both before doing anything else.

| What you see | What it means |
|---|---|
| FAIL before writing | Nothing was changed on the device |
| FAIL during the write | Some partitions may be incomplete |
| PASS, but it does not start | The files were written, but something does not fit |
| An emergency screen on the phone | The system was left incomplete |

## What to do

1. Keep the device connected to power.
2. Read the diagnosis and open the guide it suggests.
3. Export the log and the support report.
4. Fix the cause before trying again.

Rustodin never repeats a write by itself. Repeating without knowing the cause can make things worse.

If the write had started, the device usually needs a complete installation with the right firmware. See [device does not start](device-not-booting.md) and [when to stop](when-to-stop.md).
