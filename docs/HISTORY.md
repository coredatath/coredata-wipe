# Project history

This document tells how CoreData Wipe came to be: the problem it solves, the options that were studied, the decisions taken and why, what was tested and what changed in each version. It is kept up to date with every release so that anyone can follow the project from the first idea to the current version.

For the exact list of changes per version see [CHANGELOG.md](../CHANGELOG.md). For the design as it is today see [ARCHITECTURE.md](ARCHITECTURE.md).

## Contents

- [The problem](#the-problem)
- [Research and design decisions](#research-and-design-decisions)
- [Versions](#versions)
- [Test evidence](#test-evidence)
- [How the repository was published](#how-the-repository-was-published)
- [Open items](#open-items)

## The problem

[CoreData](https://coredata.pro) manages Windows computers for its customers with Datto RMM, among them laptops that are rented and later returned, resold or donated. Before a computer leaves the customer, every disk must be erased, and there must be a record of it.

Doing that by hand means a technician on site with a USB boot drive, entering the firmware setup on each machine, and often turning Secure Boot off and on again. The goal was to do it remotely and without anyone at the keyboard:

- start from Windows, through the RMM tool or a remote support session;
- erase with a recognized, open-source tool that issues certificates;
- leave Secure Boot on;
- never erase the wrong computer;
- leave a report of the state of the computer before the erasure, and the certificates after it.

## Research and design decisions

### Erasure engine: nwipe inside ShredOS

Commercial disk tools that "wipe without a USB drive" reboot the computer into a small environment copied to the disk. CoreData Wipe takes the same approach with open-source parts: [nwipe](https://github.com/martijnvanbrummelen/nwipe) does the erasure, and [ShredOS](https://github.com/PartialVolume/shredos.x86_64) is the small Linux system built around it.

ShredOS was chosen because it is actively maintained, runs entirely in RAM, starts nwipe unattended (`--autonuke`), skips USB drives (`--nousb`), supports the usual overwrite methods with verification, and writes PDF certificates and logs to a USB stick. It is GPL-2.0, which allows redistributing it with this project.

### Starting ShredOS with Secure Boot on

ShredOS images are not signed for Secure Boot, so a computer with Secure Boot on refuses to start them. These options were studied:

| Option | Result |
|---|---|
| Ask the technician to turn Secure Boot off | Rejected: it needs someone in the firmware setup of each computer, which defeats the purpose. |
| Enroll a CoreData key (MOK) with shim | Rejected: enrollment must be confirmed at the console on the next boot. |
| Sign our own boot loader with Microsoft | Rejected for now: it requires the Microsoft shim review process for a bootloader, which is long and aimed at operating system vendors. |
| **Use the boot chain already signed by Debian** | **Chosen.** Debian's shim is signed by Microsoft's third-party UEFI CA; it trusts Debian's GRUB and kernel. The kernel runs in lockdown mode and the ShredOS user space runs on top of it unchanged. |

The boot package therefore combines the Debian 13 signed shim, GRUB and Linux 6.12 with the ShredOS 0.43.1 user space and nwipe. The script `boot/construir_arranque.sh` rebuilds it from the official ShredOS image and Debian packages, and checks the hash of every input.

Two details of this choice:

- **Which shim.** Microsoft's 2011 third-party UEFI CA expires in 2026 and new computers ship trusting the 2023 CA. Older shim builds are signed only with the 2011 CA; shim 16.1 carries signatures from both, so the same package starts on old and new firmware.
- **Secured-core PCs.** Some computers sold as "Secured-core" do not trust the third-party CA at all, so no signed Linux boots on them with Secure Boot on. Instead of finding out after the restart, the app reads the firmware `db` before changing anything, predicts whether the chain will start and refuses to continue when it will not, explaining which firmware option to enable.

### Getting into the erasure environment without a USB drive

From Windows, the app creates a small FAT32 partition ("CDWIPE") on the system disk, copies the boot package to it and to the EFI system partition, adds a firmware boot entry and schedules it for the next start only (`bcdedit … bootsequence`). If anything goes wrong at boot, the following start goes back to Windows. BitLocker is suspended for exactly one restart so that it does not ask for the recovery key. Everything is reversible with "Undo" until the restart.

### Never erasing the wrong computer

The identity of the computer is written into the boot configuration when the job is prepared, and checked again inside ShredOS before nwipe starts. If it does not match, the computer powers off without erasing. The technician also has to type the serial number and tick an explicit confirmation.

### Native interface: Rust and Slint

A web-based desktop shell (Tauri) was considered and set aside in favour of a native interface. The app is written in Rust; the interface uses [Slint](https://slint.dev), which draws native-looking windows without a browser engine. The command line shares all the logic with the interface, so RMM scripts and technicians use the same code.

### License

Slint is used under the GPL-3.0, and ShredOS, nwipe and Linux are GPL-2.0 components distributed with the installer. CoreData Wipe is therefore licensed GPL-3.0-or-later. Each release carries the exact source of the GPL components it bundles (`sources-gpl-<tag>.tar`), and [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) lists every component, its version and its license. Contributions use the Developer Certificate of Origin (`Signed-off-by`).

### Code signing

Authenticode signing of the executables and the installer is planned but not done yet. Until then Windows SmartScreen may warn when the installer runs; the `SHA256SUMS` file of each release is the way to check a download.

## Versions

### 0.1.0 — internal prototype (not published)

- Command line only: machine check, templates, preparation and undo.
- First signed boot chain (Debian shim, GRUB and Linux with ShredOS), and the serial number check inside ShredOS.
- Tested end to end in QEMU with OVMF firmware and Secure Boot on.

This version was never released and is not in the Git history: the repository starts at 0.2.0, which already contains this work.

### 0.2.0 — first public release

- Windows graphical interface with the six-step wizard, customer templates with logo, and the pre-erasure report in PDF ("hoja de vida"), which is also copied to the USB stick with the certificates.
- NSIS installer with silent mode; uninstalling reverts a pending preparation.
- Fixes found while building the installer: serial number case, error handling of native commands in PowerShell, and a check that the boot entry is really in the firmware boot list.
- Open-source repository: GPL-3.0-or-later, README in English and Spanish, contributing guide, code of conduct, security policy, third-party notices, issue and pull request templates, CI.

### 0.2.1 — first test on Windows in Proxmox

The first run on a Windows virtual machine in Proxmox was blocked twice: the firmware reported an empty serial number, and C: could only shrink by 211 MB.

- The CDWIPE partition is now created in unallocated space when the disk has enough, without shrinking C:.
- When C: cannot shrink, the check names the file that prevents it (page file, hibernation file, restore points) and how to free it.
- Clearer message for an empty serial number, including how to set one in a virtual machine.

### 0.2.2 — continue without a template

The template step required creating or importing a template before going on. A built-in "default configuration" now lets the technician continue straight away.

### 0.2.3 — identity fallback and overridable blocks

- If the serial number is missing or generic, the computer is identified by its system UUID, and then by the baseboard serial number.
- Missing identity, low RAM and an undetermined Secure Boot state can be skipped explicitly by the technician; the report records it. The serial number can be typed from the label when the firmware does not report it.
- If the erasure environment cannot start, the computer restarts into Windows (`panic=10`).

### 0.3.0 — smaller and faster

The installer was about 320 MB and the check was slow on the test virtual machine.

- Everything the erasure does not need (graphics, Wi-Fi and network firmware, Mesa and LLVM, Python, Perl, multimedia, locales) is removed when the boot package is built: the compressed system goes from 285 MB to 49 MB and the installer to about 70 MB. The build checks that the erasure tools still have every library they need.
- Minimum RAM lowered from 4 GB to 2 GB (tested with 1.5 GB).
- Default erasure changed to one pass of zeros with a verification read.
- The slow "how much can C: shrink" analysis is skipped when there is enough unallocated space, and the integrity of the boot package is checked once per version at start-up.

### 0.4.0 — update check

When it opens, the app asks GitHub for the latest release and offers to download it, verify its SHA-256 against the release's `SHA256SUMS` and run the installer.

The first CI build of this version failed on Linux because the interface needs the fontconfig development files; a follow-up commit installed them. Another follow-up fixed the installer script, which resolved its paths after changing directory.

### 0.4.1 — live progress for the machine check

On the test virtual machine the check took long with no feedback, and the buttons were stretched across the page. The check now starts in the background as soon as the app opens, shows each part with its state and duration, the elapsed time and an estimate based on earlier checks on the same computer, and can be cancelled.

### 0.5.0 — English interface, screenshots and releases

- English translation of the screens, messages, errors and the PDF report, selected from the Windows display language or by the technician.
- New logo (a shield with a disk being erased and a check mark) in the app, the installer and the README.
- The built-in default configuration no longer carries CoreData's company name and contact details: it uses a fictitious provider, so certificates made without a template do not name a company that did not do the job.
- Screenshots of every step in the README.
- This history document.
- A workflow that publishes the GitHub release of every version (see below).

### 0.6.1 — review findings

The automated code review of the pull requests for 0.5.0 to 0.6.0 raised five findings. One (the Windows test reading the wrong JSON line) had already been fixed by the time 0.6.0 was merged; the other four are fixed in this version: an unformatted USB stick passing the check, the language change forgetting skipped blocks, the release workflow not repairing a release with missing files, and `release.yml` rebuilding old versions when releases are created with a personal token. The release workflow also tags the newest version at the head of `main`, so that its tag includes the CI fixes merged with it.

### 0.6.0 — USB check and Windows preparation in CI

A review of what was left before using the tool with customers put two items first:

- **Certificates lost without warning.** When no USB stick was connected, nwipe wrote the certificates to memory and they disappeared at power-off; the check only mentioned USB sticks when there was one. The check now blocks without a FAT32 or exFAT stick, and the technician can skip it explicitly.
- **Windows steps never run on Windows.** The erasure tests in QEMU started from disks built by a script, so creating the partition, copying to the EFI partition, the `bcdedit` entry and undo had only been reviewed, not run. A new CI job runs them on GitHub's disposable Windows runner on every build and checks the result. The restart, the erasure from a real installation and BitLocker still need a real machine.

### 0.5.2 — first run of the release workflow

- The first run of `publish-releases` failed before creating anything. GitHub does not let the automatic Actions token create a tag on a commit whose workflow files differ from the current ones, and every earlier version had different workflows. The workflow now creates each tag through the releases API, starts with the newest version, keeps going when an older one fails, and uses a personal access token from the `RELEASE_TOKEN` secret when one is configured.
- The "Tag" line of the nwipe certificates said "ACTIVO" also in English; it now says "ASSET". Found while checking the PDF files left on the USB stick after an erasure test of 0.5.

### 0.5.1 — dependency updates

The six pull requests opened by Dependabot were applied in one change: `sha2` 0.11, `hmac` 0.13, `base64` 0.23 and new major versions of the GitHub Actions used by CI. `sha2` and `hmac` had to move together, because each pull request alone did not build: both crates must use the same version of `digest`. A template signed with 0.4.1 was checked to still validate with the new versions, and the SHA-256 check of the boot package gave the same results.

## Test evidence

### Boot chain and erasure (QEMU with OVMF, Secure Boot on)

| Case | Result |
|---|---|
| Firmware `db` with only the 2011 CA, only the 2023 CA, and both | The chain starts in all three |
| Firmware without the third-party CA (Secured-core) | Detected before any change; preparation refused |
| Serial number matches, 2 GB RAM | Disks erased, certificates and report on the USB stick |
| UUID identity, 4 GB RAM | Disks erased |
| No identity (check skipped by the technician), 4 GB RAM | Disks erased |
| UUID does not match | Powered off without erasing; data intact |
| Serial number matches, 1.5 GB RAM | Disks erased |

The nwipe log of these runs confirms the method (zeros, no extra blank pass) and the verification of the last pass.

### Windows

- The machine check runs on the Windows runner of every CI build (Hyper-V, UEFI). Typical times there: Secure Boot keys about 1 s, computer details 1.6 s, partitions 1.5 s, shrink analysis 13.5 s, BitLocker 2 s.
- Windows in a Proxmox virtual machine: the machine check, the template steps and the installer were used; the problems found there led to versions 0.2.1 to 0.4.1.
- Preparation, restart and erasure started from a real Windows installation are still to be confirmed (see [TESTING.md](TESTING.md)).

## How the repository was published

The repository was created on GitHub when version 0.4.0 was ready. The code was then pushed as one commit per version, from 0.2.0 to 0.4.0, each with the state of the project at that version and a message starting with `Release X.Y.Z:`; later versions were committed as they were made. All commits are signed off by CoreData LLC.

The Git tags and GitHub releases were not created when those commits were pushed. The `publish-releases` workflow, added in 0.5.0 and started by hand from the Actions tab, creates them afterwards from the `Release X.Y.Z:` commits, with the notes of each version taken from the changelog. That is why the release dates shown on GitHub are later than the dates in the changelog. The installer, `SHA256SUMS` and the GPL sources are attached to the newest release; earlier releases record the source code of each version, which GitHub offers as an archive.

Dependency updates proposed by Dependabot are reviewed as pull requests. Major version bumps of cryptographic libraries are only merged after checking their changes.

## Open items

- Confirm preparation, restart and erasure on real hardware from Dell, HP and Lenovo, and on a real Windows installation with BitLocker.
- Sign the executables and the installer (Authenticode).
