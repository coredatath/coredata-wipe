# Changelog

All notable changes to this project are documented in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Fixed

- The GPL sources job asked Debian for `linux-signed-amd64` 6.12.117-1, which is the version of the binary package; the source package is 6.12.117+1. The first release run with an installer failed there before attaching anything.

### Changed

- The GPL sources download moved to `.github/scripts/descargar_fuentes_gpl.sh`: it tries every package before failing and lists all the ones it could not get, falls back to `deb.debian.org` when `pull-debian-source` fails, checks the sizes and sums of every file against its `.dsc`, and adds a `SHA256SUMS` index to the archive. The workflow also runs on pull requests that change it.

## [0.6.1] - 2026-12-23

### Fixed

- A USB stick with no file system (unformatted or RAW) passed the machine check as if its file systems were unknown, and the check promised that the certificates would be saved there. It now blocks with `usb_sin_fat`; only inventories from versions before 0.6, which do not list file systems, get the notice.
- Changing the language after skipping a block ran the machine check again and forgot the skip, so preparation failed on the block the technician had already accepted. The language change now redraws the existing check and keeps the skips.
- `publish-releases` skipped the build when the newest release already had an installer, even if `SHA256SUMS` or the GPL sources were missing (for example after an interrupted run). It now checks for all three files.
- With `RELEASE_TOKEN`, every release created by `publish-releases` also started `release.yml`, which would have rebuilt the installer of every old version and competed with `publish-releases` for the newest. Releases created by `publish-releases` carry a marker in their notes and `release.yml` skips them.

### Changed

- `publish-releases` tags the newest version at the head of `main` when `main` is still at that version, so the tag includes the CI and test fixes made after its "Release" commit, and the automatic Actions token can create it.
- `.github/CODEOWNERS`: every pull request requests a review from the maintainer.

## [0.6.0] - 2026-12-15

### Added

- The machine check blocks when no USB stick is connected, and when the connected ones have no FAT32 or exFAT partition: the erasure environment writes the pre-erasure report and the certificates there, and without one they were lost silently. Both blocks can be skipped explicitly (`--omitir sin_usb` or `usb_sin_fat`), for example to connect the stick later, and the report records it. The inventory now lists the file systems of USB disks.
- CI job `windows-preparacion`: a real preparation on the disposable Windows runner of every build, without restarting, followed by undo, with checks of the partition, the EFI files, `grub.cfg`, the firmware boot entry and the restored state.
- `diagnostico --json` includes the identity that will be checked at boot (`identidad.tipo` and `identidad.valor`), for RMM scripts.

### Changed

- The demo inventory includes a FAT32 USB stick.
- CI no longer stops when one of the runner's package repositories is unavailable during `apt-get update` (it happened with Microsoft's repository on the Ubuntu runner); it goes on with the indexes it could download.

## [0.5.2] - 2026-12-15

### Fixed

- `publish-releases` failed on its first run: the automatic Actions token may not tag older commits whose workflow files differ from the current ones. The workflow now uses the `RELEASE_TOKEN` secret when it exists, creates each tag through the releases API, starts with the newest version and keeps going when an older one fails.
- The "Tag" line of the nwipe certificates said "ACTIVO" (Spanish for "asset") even when the app was in English. It now says "ASSET" in English and "ACTIVO" in Spanish.

## [0.5.1] - 2026-12-14

### Dependencies

- `sha2` 0.10 → 0.11 and `hmac` 0.12 → 0.13, updated together (both depend on `digest` and fail to build if only one moves). Template signatures made with earlier versions are still valid, and the SHA-256 check of the boot package is unchanged.
- `base64` 0.22 → 0.23.
- GitHub Actions: `actions/checkout` v7, `actions/upload-artifact` v7, `actions/download-artifact` v8. Downloads now fail if an artifact's digest does not match.

## [0.5.0] - 2026-12-14

### Added

- English interface. The app follows the Windows display language: Spanish when Windows is in Spanish, English otherwise. "About and licenses" has a language selector; the choice is saved in `%ProgramData%\CoreDataWipe\idioma.txt`. The environment variable `CDWIPE_IDIOMA=es|en` overrides both.
- Everything the technician reads is translated: screens, machine-check messages, preparation log, error messages and the pre-erasure PDF report (its file name too). The screen texts are in `crates/gui/translations/en/LC_MESSAGES/coredata-wipe-gui.po` and the rest in `crates/core/src/i18n_en.rs`. A test fails if a marked text has no English translation.
- Screenshots of every step in `docs/screenshots/`, shown in the README.
- `docs/HISTORY.md`: the project from the first idea to this version, with the decisions taken, the alternatives that were rejected and the test evidence.
- `publish-releases` workflow, started by hand from the Actions tab. It creates the `vX.Y.Z` tag and GitHub release of every version committed as "Release X.Y.Z: …", with its notes from this file, and attaches the installer, `SHA256SUMS` and the GPL sources to the newest one.

### Changed

- New logo: application and installer icon, sidebar and "About" dialog, README header and an image for the repository's social preview (`docs/social-preview.png`).
- The default configuration, new templates and the example template use a fictitious service provider ("Servicios TI Ejemplo S.A.S." / "Example IT Services LLC", `example.com`) instead of CoreData's own details.
- The demo inventory (`ejemplos/inventario_simulado.json`) describes a typical laptop instead of the QEMU machine it was captured from.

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

Internal prototype, never published as a release; see [docs/HISTORY.md](docs/HISTORY.md).

### Added

- Command-line tool: machine check, templates, preparation, undo.
- Signed boot chain built from Debian 13 (shim, GRUB, Linux 6.12) and ShredOS 0.43.1.
- Serial number check inside ShredOS before erasing.

[Unreleased]: ../../compare/v0.6.1...HEAD
[0.6.1]: ../../releases/tag/v0.6.1
[0.6.0]: ../../releases/tag/v0.6.0
[0.5.2]: ../../releases/tag/v0.5.2
[0.5.1]: ../../releases/tag/v0.5.1
[0.5.0]: ../../releases/tag/v0.5.0
[0.4.1]: ../../releases/tag/v0.4.1
[0.4.0]: ../../releases/tag/v0.4.0
[0.3.0]: ../../releases/tag/v0.3.0
[0.2.3]: ../../releases/tag/v0.2.3
[0.2.2]: ../../releases/tag/v0.2.2
[0.2.1]: ../../releases/tag/v0.2.1
[0.2.0]: ../../releases/tag/v0.2.0
[0.1.0]: docs/HISTORY.md#010--internal-prototype-not-published
