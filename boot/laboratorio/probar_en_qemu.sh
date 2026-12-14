#!/bin/bash
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Prueba la salida de construir_arranque.sh en un PC UEFI virtual con Secure Boot activo.
# Uso: probar_en_qemu.sh <carpeta_salida> <vars.fd> <carpeta_plantillas>
# Crea un disco NVMe con: partición EFI (shim+GRUB), partición CDWIPE (kernel, initrd, nwipe.conf)
# y una partición de "datos del cliente"; más un USB FAT32 vacío para los informes.
# Requiere: qemu-system-x86, ovmf, gdisk, dosfstools, mtools, fdisk.
set -euo pipefail
OUT=$(realpath "$1"); VARS=$(realpath "$2"); TPL=$(realpath "$3")
LAB=$(mktemp -d); cd "$LAB"; export MTOOLS_SKIP_CHECK=1
sed -e 's/{{SERIAL}}/PF-RENT0815/' -e 's/{{NWIPE_OPTIONS}}/--autonuke --nogui --method=zero --verify=last --nousb --nowait/' \
    "$TPL/grub.cfg.plantilla" | grep -v '^#' > grub.cfg
for i in $(seq 1 200); do echo "CONFIDENCIAL-CLIENTE registro $i"; done > datos.txt
truncate -s 900M disco.img
sgdisk -o -n1:2048:+100M -t1:EF00 -n2:0:+420M -t2:0700 -n3:0:0 -t3:0700 disco.img >/dev/null
part(){ sgdisk -i "$1" disco.img | awk '/First sector/{f=$3}/Last sector/{l=$3}END{print f, l}'; }
for n in 1 2 3; do
  read -r F L < <(part $n); rm -f p.img; truncate -s $(( (L-F+1)*512 )) p.img; mkfs.vfat -F 32 p.img >/dev/null
  case $n in
    1) mmd -i p.img ::/EFI ::/EFI/BOOT ::/EFI/debian
       # En QEMU se usa la ruta de respaldo; en Windows real va en \EFI\CoreDataWipe\ con entrada de arranque propia
       mcopy -i p.img "$OUT/EFI/CoreDataWipe/shimx64.efi" ::/EFI/BOOT/BOOTX64.EFI
       mcopy -i p.img "$OUT/EFI/CoreDataWipe/grubx64.efi" ::/EFI/BOOT/grubx64.efi
       mcopy -i p.img grub.cfg ::/EFI/debian/grub.cfg ;;
    2) mmd -i p.img ::/boot ::/etc ::/etc/nwipe
       mcopy -i p.img "$OUT/boot/vmlinuz" "$OUT/boot/initrd.img" "$OUT/boot/version.txt" "$OUT/boot/shredos.id" ::/boot/
       mcopy -i p.img "$TPL/nwipe.conf" "$TPL/nwipe_customers.csv" "$TPL/logo.jpg" ::/etc/nwipe/ ;;
    3) mcopy -i p.img datos.txt ::/datos.txt ;;
  esac
  dd if=p.img of=disco.img bs=512 seek="$F" conv=notrunc status=none
done
truncate -s 128M usb.img; printf 'o\nn\np\n1\n2048\n\nt\nc\nw\n' | fdisk usb.img >/dev/null 2>&1
truncate -s $((127*1024*1024)) u1.img; mkfs.vfat -F 32 -n INFORMES u1.img >/dev/null
dd if=u1.img of=usb.img bs=512 seek=2048 conv=notrunc status=none
echo "Antes: $(grep -a -c CONFIDENCIAL-CLIENTE disco.img) registros del cliente en el disco"
cp "$VARS" vars.fd
timeout 600 qemu-system-x86_64 -machine q35,smm=on -global driver=cfi.pflash01,property=secure,value=on -m 4096 -smp 2 \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd -drive if=pflash,format=raw,unit=1,file=vars.fd \
  -drive file=disco.img,if=none,id=nv0,format=raw -device nvme,drive=nv0,serial=SN-INTERNO-001 \
  -device qemu-xhci -drive if=none,id=u,file=usb.img,format=raw -device usb-storage,drive=u \
  -smbios type=1,manufacturer=LENOVO,product=ThinkPad-T14-Gen3,serial=PF-RENT0815 \
  -display none -nic none &
QPID=$!
# Espera a que aparezcan los PDF en el USB (máximo 8 minutos)
for _ in $(seq 1 48); do
  sleep 10
  if mdir -b -i usb.img@@1048576 ::/ 2>/dev/null | grep -q 'system_report.*pdf'; then sleep 10; break; fi
done
kill $QPID 2>/dev/null || true; wait $QPID 2>/dev/null || true
echo "Después: $(grep -a -c CONFIDENCIAL-CLIENTE disco.img) registros del cliente en el disco"
echo "Archivos en el USB:"; mdir -b -i usb.img@@1048576 ::/ 2>/dev/null || echo "(ninguno)"
mtype -i usb.img@@1048576 ::/nwipe_log_coredata_estado_secureboot.txt 2>/dev/null | head -4 || true
echo "Laboratorio en: $LAB"
