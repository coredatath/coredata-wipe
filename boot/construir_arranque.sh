#!/bin/bash
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Construye los archivos de arranque de CoreData Wipe con Secure Boot:
#   shim (doble firma Microsoft 2011/2023) + GRUB + kernel firmados de Debian 13
#   + initrd con el sistema oficial de ShredOS y los scripts propios de CoreData.
#
# Uso (como root, en Debian o Ubuntu):
#   ./construir_arranque.sh <imagen_shredos.img> [carpeta_salida]
#
# Requiere: curl, dpkg-deb, mtools, cpio, xz-utils, zstd, kmod (depmod), python3.
# Opcional: sbsigntool (sbverify) para verificar las firmas al final.

set -euo pipefail

# ---- Versiones fijadas (actualizar en cada versión de la aplicación) ----
DEBIAN_MIRROR="https://deb.debian.org/debian"
SHIM_DEB="pool/main/s/shim-signed/shim-signed_1.51~1+deb13u1+16.1-2~deb13u1_amd64.deb"
GRUB_DEB="pool/main/g/grub-efi-amd64-signed/grub-efi-amd64-signed_1+2.12+9+deb13u4_amd64.deb"
KERNEL_DEB="pool/main/l/linux-signed-amd64/linux-image-6.12.117+deb13-amd64_6.12.117-1_amd64.deb"
KVER="6.12.117+deb13-amd64"

# Controladores que se copian al initrd (almacenamiento, USB, sistemas de archivos, red, video básico)
MODULE_DIRS=(
  drivers/nvme drivers/ata drivers/scsi drivers/mmc drivers/pci/controller
  drivers/usb/host drivers/usb/storage drivers/usb/common drivers/usb/core
  fs/fat fs/exfat fs/nls
  drivers/net/ethernet/intel drivers/net/ethernet/realtek drivers/net/usb
  drivers/gpu/drm/tiny drivers/firmware drivers/hid lib crypto
)

[ $# -ge 1 ] || { echo "Uso: $0 <imagen_shredos.img> [carpeta_salida]"; exit 1; }
[ "$(id -u)" -eq 0 ] || { echo "Ejecutar como root (el initrd contiene nodos de dispositivo)"; exit 1; }

SHREDOS_IMG=$(realpath "$1")
OUT=$(realpath -m "${2:-salida}")
KIT=$(dirname "$(realpath "$0")")
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export MTOOLS_SKIP_CHECK=1

echo "==> 1/7 Extrayendo bzImage y version.txt de la imagen de ShredOS"
OFFSET=$(python3 -c "
import struct,sys
d=open(sys.argv[1],'rb').read(512)
print(struct.unpack_from('<I', d, 446+8)[0]*512)" "$SHREDOS_IMG")
mcopy -i "$SHREDOS_IMG@@$OFFSET" ::/boot/bzImage "$WORK/bzImage"
mcopy -i "$SHREDOS_IMG@@$OFFSET" ::/boot/version.txt "$WORK/version.txt"
echo "    ShredOS $(cat "$WORK/version.txt")"

echo "==> 2/7 Descargando shim, GRUB y kernel firmados de Debian 13"
mkdir -p "$WORK/deb/x"
for p in "$SHIM_DEB" "$GRUB_DEB" "$KERNEL_DEB"; do
  curl -fsSL -o "$WORK/deb/$(basename "$p")" "$DEBIAN_MIRROR/$p"
  dpkg-deb -x "$WORK/deb/$(basename "$p")" "$WORK/deb/x"
done

echo "==> 3/7 Extrayendo el sistema de archivos de ShredOS"
python3 -I "$KIT/extraer_rootfs.py" "$WORK/bzImage" "$WORK/rootfs.cpio"
mkdir -p "$WORK/root"
(cd "$WORK/root" && cpio -idm --quiet < "$WORK/rootfs.cpio")
rm -f "$WORK/rootfs.cpio"

echo "==> 4/7 Agregando controladores firmados del kernel $KVER"
SRC="$WORK/deb/x/usr/lib/modules/$KVER"
[ -d "$SRC" ] || SRC="$WORK/deb/x/lib/modules/$KVER"
DST="$WORK/root/lib/modules/$KVER"
mkdir -p "$DST/kernel"
for d in "${MODULE_DIRS[@]}"; do
  if [ -d "$SRC/kernel/$d" ]; then
    mkdir -p "$DST/kernel/$(dirname "$d")"
    cp -r "$SRC/kernel/$d" "$DST/kernel/$d"
  fi
done
# kmod de ShredOS lee xz pero no zstd; se descomprimen (la firma queda anexada al .ko)
find "$DST" -name '*.ko.xz' -exec xz -d {} \;
find "$DST" -name '*.ko.zst' -exec zstd -q -d --rm {} \;
cp "$SRC"/modules.builtin* "$SRC"/modules.order "$DST"/ 2>/dev/null || true
depmod -b "$WORK/root" "$KVER"
echo "    $(grep -c . "$DST/modules.dep") módulos"

echo "==> 5/7 Agregando los scripts de CoreData"
cp "$KIT"/overlay/etc/init.d/* "$WORK/root/etc/init.d/"
chmod 755 "$WORK"/root/etc/init.d/S*coredata*

echo "==> 5b/7 Quitando lo que el borrado no usa (recorte.txt)"
ANTES=$(du -sm "$WORK/root" | cut -f1)
(cd "$WORK/root" && grep -v '^\s*#' "$KIT/recorte.txt" | grep -v '^\s*$' | while read -r patron; do
  for r in $patron; do [ -e "$r" ] || [ -L "$r" ] && rm -rf -- "$r"; done
done)
echo "    sistema de archivos: $ANTES MB -> $(du -sm "$WORK/root" | cut -f1) MB"
# Las herramientas del borrado deben seguir teniendo todas sus librerías
for b in usr/bin/nwipe usr/sbin/dmidecode usr/sbin/smartctl usr/sbin/hdparm usr/sbin/nvme bin/bash usr/bin/lsblk; do
  [ -e "$WORK/root/$b" ] || continue
  if chroot "$WORK/root" /usr/bin/ldd "/$b" 2>&1 | grep -q "not found"; then
    echo "ERROR: a $b le falta una librería tras el recorte" >&2
    chroot "$WORK/root" /usr/bin/ldd "/$b" | grep "not found" >&2
    exit 1
  fi
done

echo "==> 6/7 Empaquetando initrd.img (zstd)"
mkdir -p "$OUT/EFI/CoreDataWipe" "$OUT/boot"
(cd "$WORK/root" && find . | cpio -o -H newc --owner=0:0 --quiet) | zstd -T0 -19 -q -f -o "$OUT/boot/initrd.img"
cp "$WORK/deb/x/usr/lib/shim/shimx64.efi.signed" "$OUT/EFI/CoreDataWipe/shimx64.efi"
cp "$WORK/deb/x/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed" "$OUT/EFI/CoreDataWipe/grubx64.efi"
cp "$WORK/deb/x/boot/vmlinuz-$KVER" "$OUT/boot/vmlinuz"
cp "$WORK/version.txt" "$OUT/boot/version.txt"
: > "$OUT/boot/shredos.id"

echo "==> 7/7 Verificando firmas y generando sumas"
if command -v sbverify >/dev/null; then
  for f in "$OUT/EFI/CoreDataWipe/shimx64.efi" "$OUT/EFI/CoreDataWipe/grubx64.efi" "$OUT/boot/vmlinuz"; do
    echo "    $(basename "$f"):"; sbverify --list "$f" | grep issuer | sed 's/^/      /'
  done
else
  echo "    (sbverify no instalado; se omite la verificación de firmas)"
fi
{
  echo "ShredOS: $(cat "$WORK/version.txt")"
  echo "shim: $(basename "$SHIM_DEB")"
  echo "grub: $(basename "$GRUB_DEB")"
  echo "kernel: $(basename "$KERNEL_DEB")"
  echo "construido: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > "$OUT/VERSIONES.txt"
(cd "$OUT" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
echo "Listo: $OUT"
du -sh "$OUT"/boot/* "$OUT"/EFI/CoreDataWipe/*
