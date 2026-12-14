# Security Policy

CoreData Wipe deliberately destroys data. We treat two kinds of problem as security issues:

- classic vulnerabilities, such as privilege escalation, tampering with templates or the boot package, or command injection;
- **safety defects**: anything that could erase a machine, disk or partition that was not meant to be erased, skip the serial number check, or report an erasure that did not happen.

## Supported versions

| Version | Supported |
|---|---|
| 0.2.x | Yes (test release) |
| < 0.2 | No |

## Reporting a vulnerability

Please **do not open a public issue**. Use one of these private channels:

1. GitHub: the **Security** tab of this repository → **Report a vulnerability**.
2. Email: **c@coredata.pro**, with the subject line `SECURITY: CoreData Wipe`.

Please include:

- the version;
- the Windows version and computer model or firmware;
- steps to reproduce;
- the impact you observed;
- if possible, `%ProgramData%\CoreDataWipe\registro.log` and the `nwipe_log_*.txt` files.

## What to expect

- We confirm receipt within 3 business days.
- We send a first assessment within 10 business days.
- We agree on a disclosure date with you. Our aim is to publish a fix and a security advisory within 90 days, sooner for problems that can cause unintended data loss.
- We credit reporters in the advisory unless they prefer to stay anonymous.

## Scope

In scope:

- the code in this repository;
- the boot package it builds;
- the published installers.

Out of scope:

- vulnerabilities in ShredOS, nwipe, shim, GRUB or the Linux kernel themselves. Please report those to the upstream projects; we will update the bundled versions once fixes are available.

## Verifying downloads

Every release publishes `SHA256SUMS` for its assets. Check the installer before you run it:

```powershell
Get-FileHash .\CoreDataWipe-0.2.0-setup.exe -Algorithm SHA256
```
