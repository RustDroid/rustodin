# To do

Small known gaps. Larger plans are in the [roadmap](ROADMAP.md).

## Protocol

- [ ] Confirm the number of parts in a sequence for old devices. The sources say 800 and 240.
- [ ] Confirm whether old devices accept a total size of 64 bits.
- [ ] Find out which bootloaders need zero-length packets, and whether a COM port on Windows works without them.
- [ ] Learn what a device does after a failed part, before considering any retry.

## Application

- [ ] Confirm on a real device that the sideload finds the result in the log of each recovery.

## Tests

- [ ] Test the COM port of Windows against an emulated device. Today the same code runs on Linux only.
- [ ] Run the installers of each system in a clean virtual machine, by hand, before the first release.

## Project

- [ ] Put the license texts of the libraries inside the packages.
