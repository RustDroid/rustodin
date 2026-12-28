# What Download Mode is

Download Mode is a screen of the bootloader where the device receives firmware through the USB cable. Android is not running at that point.

```mermaid
flowchart LR
  on["Android running"] --> off["Powered off"]
  off --> dl["Download Mode"]
  dl --> back["Back to Android"]
```

## How to enter

The buttons depend on the generation of the device. These are the usual combinations.

| Device | With the device off |
|---|---|
| No Home or Bixby button | Hold Volume Up and Volume Down, then connect the cable to the computer |
| With a Bixby button | Hold Volume Down and Bixby, then connect the cable |
| With a physical Home button | Hold Volume Down, Home and Power |

A warning screen appears first. Read it, then press Volume Up to continue.

If Android is running and USB debugging is authorized, the **Device** page of Rustodin can restart the device straight into Download Mode.

## How to leave

Hold Volume Down and Power for more than seven seconds. The device restarts normally as long as nothing was being written.

> [!CAUTION]
> Never force a restart while a flash is running. An interrupted write can leave the device unable to start.

Newer Samsung software may restrict or change this mode. If the combination does nothing, look for the instructions of your exact model.
