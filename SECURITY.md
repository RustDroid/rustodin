# Security

## Reporting a vulnerability

Report it privately, through [GitHub's private reporting form](https://github.com/xiaowin9556/rustodin/security/advisories/new). Please do not open a public issue.

If the form is not available, open an issue that only asks for a private contact, without any detail.

Include the version, the system, the steps and, when it involves a file, the file or a way to build one. Remove serial numbers, IMEIs and account names.

## In scope

- A firmware file, partition table or device reply that makes Rustodin crash, hang, use memory without limit, or write outside the folder it was told to use.
- A way to write to a device without the setting, the analysis and the confirmation that Rustodin requires.
- A wrong destination: an image that reaches a partition it does not belong to.
- Personal data in a log, an export or a support report that was supposed to be hidden.

## Out of scope

- Vulnerabilities in Samsung devices. Report those to [Samsung Mobile Security](https://security.samsungmobile.com).
- Bypassing FRP, Knox, KG, RMM, Secure Boot, signatures or administrator locks. Rustodin does not help with this, and such requests are closed.

## Supported versions

Only the most recent version gets fixes. There is no stable release yet.

## What Rustodin does to protect you

- No network access, except to the ADB server on this computer and, only when you ask for it, the download of ADB from Google. The version and its SHA-256 are fixed in the program, and any other file is refused. No telemetry and no automatic updates.
- No administrator rights. On Linux, a udev rule gives access to the device.
- Firmware is untrusted input: limits on sizes and counts, no paths outside the destination, no links, and fuzz tests for the parsers.
- Serial numbers, IMEIs, MAC addresses, e-mail addresses and the name of the home folder are removed from logs and reports.
- Every partition is checked before the first byte is written, and a failed write is never repeated automatically.

An MD5 that matches shows that a file is complete. It does not show who made it. Get firmware from a source you trust.
