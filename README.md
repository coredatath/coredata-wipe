<p align="center">
  <img src="docs/logo.png" alt="CoreData Wipe logo" width="160">
</p>

<h1 align="center">CoreData Wipe</h1>

<p align="center">
  <strong>Remote, unattended secure erasure of Windows computers</strong><br>
  nwipe and ShredOS · Secure Boot stays on · no USB boot media · certificates and a PDF report for every computer
</p>

<p align="center">
  <a href="https://github.com/coredatath/coredata-wipe/actions/workflows/build.yml"><img alt="Build" src="https://github.com/coredatath/coredata-wipe/actions/workflows/build.yml/badge.svg"></a>
  <a href="https://github.com/coredatath/coredata-wipe/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/coredatath/coredata-wipe?label=release"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <img alt="Platform: Windows 10 and 11" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6">
</p>

<p align="center">
  <a href="#screenshots">Screenshots</a> ·
  <a href="../../releases/latest">Download</a> ·
  <a href="docs/HISTORY.md">Project history</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="README.es.md">Leer en español</a>
</p>

> [!CAUTION]
> CoreData Wipe **permanently destroys all data on every internal disk** of the computer it is run on. That is its purpose. Read [Safeguards](#safeguards) before using it, and try it in a virtual machine first.

CoreData Wipe runs on the Windows computer to be erased: locally, through remote support, or silently from an RMM tool such as Datto RMM. It works in five steps:

1. It checks the machine.
2. It produces a pre-erasure inventory report in PDF.
3. It copies a small, signed boot environment to a new 512 MB partition.
4. It schedules a one-time boot into it.
5. On restart, [ShredOS](https://github.com/PartialVolume/shredos.x86_64) and nwipe erase every internal disk, without anyone at the keyboard, and write the erasure certificates to a USB stick.

It was built by [CoreData](https://coredata.pro) to decommission rented laptops at customer sites without sending a technician.

## How it works

```
Windows (CoreData Wipe)                      Next boot (one time only)
─────────────────────────                    ───────────────────────────────────────────
1. Check: Secure Boot keys, BitLocker,       UEFI firmware
   RAM, free space, serial number              └─ shimx64.efi   signed by Microsoft (UEFI CA 2011 + 2023)
2. Pre-erasure report (PDF)                       └─ grubx64.efi   signed by Debian
3. Shrink C: by 528 MB, create a hidden             └─ Linux 6.12  signed by Debian (lockdown mode)
   FAT32 partition "CDWIPE"                              └─ ShredOS 0.43.1 user space
4. Copy boot files to it and to the                          ├─ serial number check: powers off if it does not match
   EFI system partition                                      ├─ nwipe: method, rounds, verification from the template
5. bcdedit: one-time boot entry                              └─ certificates + report → USB stick
6. Suspend BitLocker for one restart
```

The boot chain uses Debian's signed shim, GRUB and kernel. It therefore works on computers that trust the Microsoft third-party UEFI CA, which covers the vast majority of PCs, without turning Secure Boot off.

## Features

- **Native Windows interface** (Rust and [Slint](https://slint.dev)). A six-step wizard: start, template, machine check, work order, confirmation and preparation.
- **Silent command line** for RMM tools, with JSON output and documented exit codes.
- **Customer templates** (`.cdwipe`):
  - organization, customer, technician and logo for the certificates;
  - erasure method, rounds and verification;
  - export and import between machines, with optional HMAC signing.
- **Pre-erasure report** in PDF: hardware, disks, battery health, Secure Boot and BitLocker state, and the planned erasure. It is saved on the machine and also delivered to the USB stick with the certificates.
- **Secure Boot check before any change.** The app reads the firmware's `db` and predicts whether the signed boot chain will start. It refuses to continue on machines that will not boot it, such as Secured-core PCs.
- **Reversible until restart.** "Undo" removes the boot entry and the partition and gives the space back to C:.

## Screenshots

The screenshots are from demo mode (`CDWIPE_DEMO=1`), which runs the whole wizard with a sample inventory and writes the boot files to a folder instead of the disk. The customer and the computer are fictional.

| | |
|---|---|
| ![Start](docs/screenshots/01-start.png) | ![Customer templates](docs/screenshots/02-templates.png) |
| **Start.** What the app will do, and the state of the bundled erasure environment. | **Template.** The built-in default configuration and the customer templates. |
| ![Template editor](docs/screenshots/03-template-editor.png) | ![Machine check in progress](docs/screenshots/04-computer-check-running.png) |
| **Template editor.** Provider, customer, erasure method, certificate options and logo. | **Machine check in progress.** Each part with its duration, and an estimate from earlier checks on the same computer. It can be cancelled. |
| ![Machine check result](docs/screenshots/05-computer-check.png) | ![Work order](docs/screenshots/06-work-order.png) |
| **Machine check result.** Blocking issues and warnings, hardware, Secure Boot, BitLocker and the disks that will be erased. | **Work order.** Order number, asset tag, serial number and notes, and the pre-erasure report. |
| ![Confirmation](docs/screenshots/07-confirm.png) | ![Preparation](docs/screenshots/08-preparation.png) |
| **Confirmation.** The technician types the serial number and accepts that the erasure cannot be undone. | **Preparation.** Each step as it runs. Until the restart, everything can be undone. |
| ![About and language](docs/screenshots/09-about-language.png) | ![Pre-erasure report](docs/screenshots/10-pre-erasure-report.png) |
| **About.** License, third-party components and the language selector. | **Pre-erasure report** (first page of the PDF). |

## Safeguards

- The machine identity is checked twice: when the job is prepared, and again inside ShredOS before erasing. It uses the first useful identifier among the SMBIOS system serial, the system UUID and the baseboard serial; generic values ("To be filled by O.E.M.", empty, all zeros) are skipped. On mismatch the machine powers off without erasing, and the next start goes back to Windows. If no identifier is usable, the technician can skip the check explicitly, and the pre-erasure report records it.
- The technician must type the serial number and tick an explicit confirmation.
- Secure Boot compatibility, BitLocker state, RAM (2 GB minimum) and free space are checked before anything is written.
- The boot entry is one-time (`bootsequence`). If the erasure environment fails to start, the next restart returns to Windows.
- USB disks are never erased (`--nousb`).
- A FAT32 or exFAT USB stick must be connected when the job is prepared, because the certificates are written to it and are lost otherwise. The technician can skip this check explicitly (for example, to connect the stick later); the report records it.

## Requirements

| | |
|---|---|
| Windows | Windows 10 or 11, 64-bit, UEFI mode, GPT system disk |
| Secure Boot | Off, or on with the Microsoft UEFI CA 2011 or 2023 in `db` |
| Memory | 2 GB or more (the erasure environment runs entirely in RAM) |
| Disk | About 514 MB of unallocated space on the system disk, or C: able to shrink by about 600 MB |
| Certificates | A FAT32 or exFAT USB stick connected during the erasure |

Not supported: legacy BIOS mode, Secured-core PCs that do not trust the third-party CA, Windows on ARM.

## Project status

Version 0.6 is a **test release**. It has not been used on customer machines yet.

| Area | Status |
|---|---|
| Boot chain with Secure Boot (2011-only, 2023-only and mixed `db`) | Tested in QEMU/OVMF |
| Full erasure, certificates and report on USB | Tested in QEMU/OVMF |
| Rejection of Secured-core firmware | Tested in QEMU/OVMF |
| Machine check on Windows | Run on Windows in a Proxmox virtual machine and on the Windows runner of every CI build |
| Windows preparation steps (partition, EFI files, one-time boot entry, undo) | Run on the Windows runner of every CI build, without restarting |
| Restart and erasure started from a real Windows installation, BitLocker suspension | **Not yet confirmed** |
| Firmware from Dell, HP, Lenovo | Not yet tested |
| Code signing | Pending |

See [docs/TESTING.md](docs/TESTING.md) for the test plan and [docs/HISTORY.md](docs/HISTORY.md) for how the project got here, with every decision and test result.

## Install

Download `CoreDataWipe-<version>-setup.exe` from the [latest release](../../releases/latest) and check it against `SHA256SUMS`. Every version, its notes and its source code are listed under [Releases](../../releases); the changes are summarized in [CHANGELOG.md](CHANGELOG.md). The installer accepts `/S` for silent installation.

## Updates

When it opens, CoreData Wipe checks GitHub for a newer release. If there is one, it offers to download it, verify its SHA-256 against the release's `SHA256SUMS` and run the installer. It sends nothing about the machine; it only requests the public release information. Set the environment variable `CDWIPE_SIN_ACTUALIZACIONES=1` to turn the check off, for example in networks without internet access.

## Usage

### Graphical interface

Open **CoreData Wipe** from the Start menu (it asks for administrator rights) and follow the steps. Templates are stored in `%ProgramData%\CoreDataWipe\plantillas`. Reports and the activity log are in `%ProgramData%\CoreDataWipe\informes` and `registro.log`.

### Command line (RMM)

```powershell
$cli = "C:\Program Files\CoreData Wipe\coredata-wipe.exe"

& $cli --json diagnostico --serial PF1ABC23            # check only, changes nothing
& $cli --json preparar --plantilla cliente.cdwipe `
       --orden OT-2026-0001 --serial PF1ABC23 --si --reiniciar 60
& $cli --json deshacer --si                            # cancel before the restart
```

| Exit code | Meaning |
|---|---|
| 0 | Success |
| 2 | Blocked by the machine check |
| 3 | Invalid template, job or boot package |
| 4 | System error |
| 5 | Cancelled |

### Language

The interface, messages and the PDF report are available in Spanish and English. The app follows the Windows display language (Spanish if Windows is in Spanish, English otherwise); "About and licenses" has a selector, and `CDWIPE_IDIOMA=es` or `CDWIPE_IDIOMA=en` overrides both. The command line options and JSON field names are in Spanish in both cases, so scripts work the same everywhere.

## Building from source

See [docs/BUILDING.md](docs/BUILDING.md). In short:

```sh
cargo test                                            # all platforms
cargo build --release --target x86_64-pc-windows-gnu  # Windows binaries
sudo boot/construir_arranque.sh shredos.img out/      # boot package from the official ShredOS image
instalador/construir_instalador.sh <exe dir> out/     # installer (NSIS)
```

## Repository layout

| Path | Contents |
|---|---|
| `crates/core` | Templates, Secure Boot analysis, machine check, PDF report, boot plan, Windows operations (PowerShell) |
| `crates/cli` | Command line |
| `crates/gui` | Slint interface |
| `boot/` | Script that builds the signed boot package from ShredOS and Debian, and the ShredOS start-up scripts |
| `instalador/` | NSIS installer |
| `crates/gui/translations` | English translation of the screens (gettext `.po`) |
| `docs/` | Architecture, building, testing, project history and screenshots |
| `licenses/` | Licenses of bundled third-party components |

## License

CoreData Wipe is free software, licensed under the [GNU General Public License v3.0 or later](LICENSE).

The installer also distributes third-party software under its own licenses, among them ShredOS and nwipe (GPL-2.0), GRUB (GPL-3.0), Linux (GPL-2.0), shim (BSD) and Slint (GPL-3.0). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the full list, the exact versions and where to get their source code.

CoreData Wipe is not affiliated with or endorsed by the ShredOS, nwipe, Debian or Microsoft projects. All trademarks belong to their owners.

## Disclaimer

This software is provided "as is", without warranty of any kind (see sections 15 and 16 of the license). You are responsible for having authorization to erase a machine and for checking that it is the right one. Overwriting is the method nwipe uses. Whether it is enough for a given standard or regulation (NIST SP 800-88 or others) depends on the media and on your own policy.

## Contributing and security

- Contributions are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).
- Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), never in a public issue.

## Acknowledgments

CoreData Wipe exists thanks to:

- the [nwipe](https://github.com/martijnvanbrummelen/nwipe) and [ShredOS](https://github.com/PartialVolume/shredos.x86_64) projects, which do the actual erasure;
- the Debian Secure Boot team, whose signed shim, GRUB and kernel make the boot chain possible;
- [Slint](https://slint.dev) for the user interface.
