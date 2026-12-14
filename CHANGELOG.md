# Changelog

All notable changes to this project are documented in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.4.1] - 2026-12-14

### Changed

- The machine check starts in the background as soon as the app opens, so it is usually finished by the time the technician reaches that step.
- The check shows live progress: each part with its state and duration, the elapsed time and an estimate based on the last checks on the same machine. It can be cancelled.
- Fixed the layout of the check page while it runs (buttons were stretched).
- The installer script resolves its input paths before changing directory, and CI installs the libraries the Linux interface build needs.

## [0.4.0] - 2026-12-14

### Added

- Update check. When the app opens it asks GitHub for the latest release (`releases/latest`, which never returns drafts or pre-releases). If it is newer, a banner offers "Actualizar ahora": it downloads the installer and `SHA256SUMS` from the same release, checks the SHA-256, runs the installer and closes the app. Templates and reports are kept. Set `CDWIPE_SIN_ACTUALIZACIONES=1` to turn the check off. The command line has `buscar-actualizacion`.

### Changed

- While the boot package is being verified, the start page shows a neutral "verifying" state instead of an error.

## [0.3.0] - 2026-12-14

### Changed

- Erasure environment trimmed: GPU, Wi-Fi and network firmware, LLVM/Mesa, Python, Perl, multimedia libraries, locales and network services are removed at build time (`boot/recorte.txt`). The root file system goes from 958 MB to 226 MB, the compressed initrd from 285 MB to 49 MB, and the installer from 319 MB to about 70 MB. The build checks that the erasure tools still have all their libraries.
- Minimum RAM lowered from 4 GB to 2 GB.
- Default erasure is now one zero pass plus a verification read (two passes instead of three). With the zero method, nwipe no longer repeats the final zero pass.
- The app verifies the boot package once per version when it starts, and fully again right before preparing.
- The machine check skips the slow "how much can C: shrink" analysis when the disk already has enough unallocated space or the CDWIPE partition exists.
- The duration of each machine check and preparation step is written to `registro.log`.
- The installer no longer recompresses the already compressed boot package.

## [0.2.3] - 2026-12-14

### Added

- Machine identity fallback. ShredOS verifies the first useful identifier before erasing: system serial, then system UUID, then baseboard serial. The kernel parameter is now `coredata_id=serial:…|uuid:…|placa:…|ninguna`.
- Overridable blocks: missing identity, low RAM and undetermined Secure Boot state can be skipped by the technician with an explicit checkbox (`--omitir` on the command line). Skipped blocks are recorded in the pre-erasure report.
- When the firmware reports no serial, the technician can type it from the device label. It goes to the report and to the certificate tag as `S/N …`.
- `panic=10` on the kernel command line: if the erasure environment cannot start, the machine reboots back into Windows.

### Changed

- Confirmation asks for the serial number when the machine is identified by it, and for the Windows computer name otherwise.

## [0.2.2] - 2026-12-14

### Added

- Built-in "Configuración predeterminada": the template step lets you continue without creating or importing a template. It uses CoreData as provider, no customer data, and one random pass with verification and a final zero pass. The command line uses it when `--plantilla` is omitted.

## [0.2.1] - 2026-12-14

### Changed

- The CDWIPE partition is created in unallocated space on the system disk when there is enough, instead of shrinking C:. Undo only extends C: when it was shrunk.
- When C: cannot shrink enough, the machine check names the file that blocks it (from defrag event 259) and explains how to free it.
- Clearer message when the firmware reports no serial number, including how to set one in a virtual machine.

## [0.2.0] - 2026-12-14

First public release, for testing.

### Added

- Windows graphical interface (Slint): template editor with logo, machine check, work order, confirmation, preparation, undo and restart control.
- Pre-erasure report ("hoja de vida") in PDF. It is saved on the machine and delivered to the USB stick together with the nwipe certificates.
- Windows installer (NSIS) with silent mode. Uninstalling first reverts a pending preparation.
- Activity log in `%ProgramData%\CoreDataWipe\registro.log`.

### Changed

- The serial number written to the boot configuration uses the exact case reported by the firmware, so ShredOS does not power off on a case-only difference.
- Native commands in PowerShell scripts run through a helper, so an expected `bcdedit` or `mountvol` error no longer aborts the script.
- The boot entry is checked against the firmware boot list, and added to it if missing.
- Licensed under GPL-3.0-or-later.

## [0.1.0] - 2026-12-10

### Added

- Command-line tool: machine check, templates, preparation, undo.
- Signed boot chain built from Debian 13 (shim, GRUB, Linux 6.12) and ShredOS 0.43.1.
- Serial number check inside ShredOS before erasing.

[Unreleased]: ../../compare/v0.4.1...HEAD
[0.4.1]: ../../releases/tag/v0.4.1
[0.4.0]: ../../releases/tag/v0.4.0
[0.3.0]: ../../releases/tag/v0.3.0
[0.2.3]: ../../releases/tag/v0.2.3
[0.2.2]: ../../releases/tag/v0.2.2
[0.2.1]: ../../releases/tag/v0.2.1
[0.2.0]: ../../releases/tag/v0.2.0
[0.1.0]: ../../releases/tag/v0.1.0
