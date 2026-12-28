# Find the right model

The model number decides which firmware fits. The commercial name is not enough: one name can cover devices with different processors.

Look for a code that starts with **SM-**, such as `SM-S918B`.

- **On the device:** Settings > About phone > Model number.
- **In Rustodin:** connect with ADB and open the **Device** page.
- **On the case or box:** the code is printed on the label, unless parts were replaced.
- **In Download Mode:** some devices show it on the `PRODUCT NAME` line.

## Every character counts

| Code | Meaning |
|---|---|
| `SM-S918B` | International version |
| `SM-S918U` | Version sold by operators in one market |
| `SM-S9180` | Another market, with different firmware |

These three look alike and share a commercial name, but their firmware is not interchangeable.

> [!WARNING]
> Do not trust a model reported by a modified system. If the software was changed before, compare it with the label or with the Download Mode screen.
