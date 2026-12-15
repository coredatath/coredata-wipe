# Testing

> [!WARNING]
> Real preparation erases the machine on the next restart. Use virtual machines with snapshots.

## Automated tests

`cargo test` covers:

- templates and signatures;
- `nwipe.conf` and `grub.cfg` generation;
- Secure Boot `db` parsing, with fixtures from four firmware configurations;
- the machine check;
- the boot plan;
- the PDF report;
- logo processing.

The `windows-preparacion` job of every CI build also runs a real preparation on GitHub's disposable Windows runner (`.github/scripts/probar_preparacion.ps1`): it prepares without restarting, checks the CDWIPE partition and its files, the EFI files, `grub.cfg` and the one-time boot entry, undoes everything and checks that C:, the firmware boot entries and the EFI partition are back as they were. It cannot test the restart, the erasure or BitLocker, which the runner does not use.

## Simulation

```sh
coredata-wipe preparar --plantilla ejemplos/cliente_ejemplo.cdwipe --orden OT-1 \
  --serial PF-RENT0815 --paquete out/ --simular sim/ --inventario ejemplos/inventario_simulado.json
```

This writes `sim/ESP` and `sim/CDWIPE` exactly as they would be written on the machine. `boot/laboratorio/probar_en_qemu.sh` builds a disk from them and boots it in QEMU with OVMF and Secure Boot on. You can choose among four `db` variants: 2011 only, 2023 only, both, and Secured-core.

## Virtual machine test plan (Proxmox VE)

Proxmox VE 9.1 or later, on an Intel or AMD host.

| Setting | Value |
|---|---|
| OS type | Windows 11 |
| Machine / BIOS | q35 / OVMF (UEFI) |
| EFI disk | Pre-enrolled keys (`ms-cert=2023k`: 2011 and 2023 certificates) |
| TPM | v2.0 |
| Disk | SATA, 64 GB |
| Memory | 4 GB or more (Windows 11 needs 4 GB; the erasure environment needs 2 GB) |
| SMBIOS type 1 | Manufacturer, product and **serial** set (for example `PF-PRUEBA01`) |
| USB | Pass through a FAT32 or exFAT stick |

Install Windows 11, create a test file on the desktop, install CoreData Wipe, then shut down and take a snapshot.

| # | Test | Expected result |
|---|---|---|
| 1 | Create a template with a PNG logo, then export, delete and import it | The template comes back with a square logo |
| 2 | Machine check | Eligible; Secure Boot on and compatible; the configured serial |
| 3 | Enable BitLocker, then check again | Warning while encrypted; block while encryption is in progress |
| 4 | Generate the PDF report | Logo, hardware, disk, Secure Boot, BitLocker and method are correct |
| 5 | Prepare with "do not restart", inspect, then undo | Hidden 512 MB FAT32 partition and a "CoreData Wipe" entry in `bcdedit /enum firmware`; after undo both are gone and C: has its size back |
| 6 | Prepare, change the SMBIOS serial, boot | ShredOS powers off without erasing; with the right serial back, Windows starts and the app offers undo |
| 7 | Prepare with "restart in 1 minute", with the USB stick attached | Signed boot, nwipe at 100 % with verification; on the USB: report PDF, nwipe certificates and logs; Windows no longer starts |
| 8 | Command line: `diagnostico`, `preparar --si`, `deshacer --si` with `--json` | JSON output and exit code 0 |
| 9 | Prepare, then uninstall | The uninstaller reverts the preparation first |

When something fails, collect:

- a screenshot;
- `%ProgramData%\CoreDataWipe\registro.log`, `estado.json` and `error.log`;
- for boot problems, the VM console;
- the `nwipe_log_*.txt` files from the USB stick.

## Hardware matrix

Before using CoreData Wipe on customer machines, test at least one model each from Dell, HP and Lenovo. Firmware handles one-time boot entries differently from OVMF.
