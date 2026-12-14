# Architecture

## Components

```
crates/core   Pure logic plus the Windows platform layer
  template      .cdwipe templates: validation, HMAC signature, logo
  job           Work order and serial number rules
  preflight     Inventory model and machine check (blocks and warnings)
  secureboot    EFI_SIGNATURE_LIST parser: which Microsoft CAs are in db
  bootpkg       Boot package verification (SHA256SUMS)
  nwipe_conf    nwipe.conf and customers CSV
  grub          grub.cfg with the nwipe options and the expected serial number
  informe_pdf   Pre-erasure report (dependency-free PDF writer)
  plan          Exact list of files for the EFI partition and the CDWIPE partition
  preparar      Orchestrates preparation and undo; simulation mode
  platform      Windows operations through embedded PowerShell scripts
crates/cli    Command line for RMM tools
crates/gui    Slint interface; demo mode outside Windows
boot/         Builds the signed boot package and holds the ShredOS start-up scripts
instalador/   NSIS installer
```

## Preparation sequence

1. **Inventory.** PowerShell reads: Secure Boot state and `db`, BitLocker, disks, battery, SMBIOS serial number, how far C: can shrink, and RAM.
2. **Machine check.** The check produces blocks (stop) and warnings (continue). `secureboot` predicts whether the shim will start:

   | Secure Boot | Microsoft UEFI CA in `db` | Result |
   |---|---|---|
   | Off | — | Boots |
   | On | 2011 or 2023 | Boots |
   | On | Neither (Secured-core) | Blocked |
   | Unknown | — | Blocked |

3. **Plan.** The plan is the list of files to write:
   - EFI partition: `\EFI\CoreDataWipe\shimx64.efi`, `\EFI\CoreDataWipe\grubx64.efi` and `\EFI\debian\grub.cfg`. The Debian-signed GRUB reads its configuration from that fixed path; an existing foreign `grub.cfg` is backed up and restored on undo.
   - CDWIPE partition: `boot\vmlinuz`, `boot\initrd.img`, `boot\version.txt` and `boot\shredos.id`; `etc\nwipe\nwipe.conf`, `nwipe_customers.csv` and `logo.jpg`; and `coredata\informe_previo_<order>.pdf` with its JSON.
4. **Apply.** Each step saves its state in `%ProgramData%\CoreDataWipe\estado.json`, so undo can revert whatever was done:
   - shrink C: and create a 512 MB FAT32 partition, then copy the files and remove its drive letter;
   - mount the EFI partition (`mountvol /S`), copy the files, unmount;
   - run `bcdedit /copy {bootmgr}` and set `path`, make sure the entry is in the firmware list, then set `{fwbootmgr} bootsequence` (one-time boot);
   - run `Suspend-BitLocker -RebootCount 1`.
5. **Restart** after the chosen delay, or later.

## Inside ShredOS

The ShredOS start-up scripts are in `boot/overlay/etc/init.d`:

- `S05coredata-modules`: loads the Debian kernel modules.
- `S06coredata-sbstate`: records the Secure Boot and lockdown state for the logs.
- `S39coredata`: runs before nwipe starts.
  - Reads `coredata_id=` from the kernel command line (`serial:…`, `uuid:…`, `placa:…` or `ninguna`) and compares it, case-insensitively, with `dmidecode -s system-serial-number`, `system-uuid` or `baseboard-serial-number`. If they differ, it powers off without erasing. `ninguna` means the technician skipped the check.
  - Copies the pre-erasure report from the CDWIPE partition to RAM.
  - After the erasure, makes sure the report and the verification logs are copied to the USB stick together with the nwipe certificates.

nwipe runs with `--autonuke --nogui --nousb --nowait` plus the method, rounds and verification from the template. ShredOS's `archive_log.sh` writes the PDF certificates and logs to the first FAT or exFAT USB drive.

## Undo

Undo deletes the firmware boot entry, removes the ESP files (restoring a backed-up `grub.cfg`), deletes the CDWIPE partition, extends C: and resumes BitLocker. It is available until the restart, and afterwards too if the erasure did not start (for example after a serial number mismatch).

## Languages

The source texts are Spanish. English comes from two tables built into the executable:

- the screens use Slint's `@tr()` with the gettext catalog `crates/gui/translations/en/LC_MESSAGES/coredata-wipe-gui.po`, compiled in by `build.rs` (`with_bundled_translations`);
- texts built in Rust (machine-check messages, preparation log, errors, the PDF report) use the `tr!` macro of `crates/core/src/i18n.rs`, which looks them up in `crates/core/src/i18n_en.rs`.

At start-up the app picks the language from `CDWIPE_IDIOMA`, then the saved choice (`idioma.txt` in the data folder), then the Windows display language. The command line and the JSON it prints keep Spanish identifiers in every language.
