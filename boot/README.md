# CoreData Wipe — kit de arranque con Secure Boot

Genera los archivos que la aplicación de Windows copia al equipo para arrancar
ShredOS/nwipe **con Secure Boot activo**, sin USB de arranque.

Cadena de arranque:

```
Firmware UEFI (Secure Boot activo)
  -> shimx64.efi   (Debian 13, firmado por Microsoft UEFI CA 2011 y Microsoft UEFI CA 2023)
  -> grubx64.efi   (Debian 13, firmado por Debian Secure Boot CA)
  -> vmlinuz       (kernel Debian 6.12, firmado por Debian; modo lockdown)
  -> initrd.img    (sin firma; sistema oficial de ShredOS 0.43.1 + controladores firmados + scripts CoreData)
```

## Contenido

| Ruta | Para qué |
| --- | --- |
| `construir_arranque.sh` | Descarga la cadena firmada de Debian, extrae ShredOS de su imagen oficial y genera la salida |
| `extraer_rootfs.py` | Saca el sistema de archivos de ShredOS que viene embebido en su `bzImage` |
| `overlay/etc/init.d/S05coredata-modules` | Carga los controladores firmados según el hardware |
| `overlay/etc/init.d/S06coredata-sbstate` | Registra el estado de Secure Boot y lockdown (llega al USB) |
| `overlay/etc/init.d/S39coredata` | Verifica el serial del equipo (`coredata_serial=`) y apaga sin borrar si no coincide |
| `plantillas/grub.cfg.plantilla` | `grub.cfg` por trabajo; va en `\EFI\debian\grub.cfg` de la partición EFI |
| `plantillas/nwipe.conf`, `nwipe_customers.csv`, `logo.jpg` | Ejemplo de configuración del certificado |
| `laboratorio/generar_firmwares.py` | Crea 4 firmwares de prueba: viejo 2011, común, nuevo 2023, Secured-core |
| `laboratorio/probar_en_qemu.sh` | Arranca la salida en un PC virtual y comprueba borrado y PDF en el USB |

## Construir

En Debian o Ubuntu, como root:

```
apt install curl mtools cpio xz-utils zstd kmod python3 sbsigntool
./construir_arranque.sh shredos-2025.11_32_x86-64_v0.43.1_20261010.img salida
```

Tarda menos de un minuto. La salida:

```
salida/EFI/CoreDataWipe/shimx64.efi   -> partición EFI \EFI\CoreDataWipe\
salida/EFI/CoreDataWipe/grubx64.efi   -> partición EFI \EFI\CoreDataWipe\
salida/boot/vmlinuz                   -> partición CDWIPE /boot/
salida/boot/initrd.img  (~285 MB)     -> partición CDWIPE /boot/
salida/boot/version.txt, shredos.id   -> partición CDWIPE /boot/
salida/VERSIONES.txt, SHA256SUMS
```

La aplicación de Windows agrega en la partición CDWIPE `/etc/nwipe/nwipe.conf`,
`nwipe_customers.csv` y `logo.jpg`, y en la partición EFI `\EFI\debian\grub.cfg`
(generado desde la plantilla).

## Probar

```
apt install qemu-system-x86 ovmf gdisk dosfstools fdisk
pip install virt-firmware
cd /tmp && python3 /ruta/kit/laboratorio/generar_firmwares.py
/ruta/kit/laboratorio/probar_en_qemu.sh /ruta/salida /tmp/vars_nuevo_2023.fd /ruta/kit/plantillas
```

Resultado esperado en `vars_viejo_2011`, `vars_comun` y `vars_nuevo_2023`: 0 registros del
cliente después, 2 PDF en el USB y `secureboot: Secure boot enabled` en el registro.
En `vars_securedcore`: el firmware rechaza el cargador y el disco queda intacto.

## Mantenimiento

- Las versiones de Debian están fijadas al inicio de `construir_arranque.sh`. Actualizarlas
  cuando Debian publique un shim, GRUB o kernel nuevo; Windows puede revocar versiones viejas
  mediante `dbx`/SBAT.
- No usar `--autopoweroff` ni `shredos_autoreboot`: sin USB conectado, ShredOS apagaría
  con los PDF solo en memoria.
- La memoria USB de informes debe ser FAT32/exFAT y no contener `/boot/shredos.id`.

## Licencias

nwipe y ShredOS: GPL v2. Al distribuir esta salida hay que publicar el código fuente de las
versiones exactas (ShredOS con `make legal-info` de Buildroot y los paquetes fuente de Debian)
y los scripts de `overlay/` como GPL v2.
