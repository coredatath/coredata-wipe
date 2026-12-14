#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
"""Extrae el sistema de archivos de ShredOS (initramfs embebido) desde su bzImage.

Uso: extraer_rootfs.py <bzImage> <salida.cpio>

El bzImage de ShredOS lleva el kernel comprimido con gzip y, dentro del kernel,
el initramfs (rootfs.cpio) también comprimido con gzip. El script busca ambos.
"""
import sys
import zlib
import lzma

MIN_SIZE = 10_000_000  # descarta coincidencias pequeñas que no son el payload


def gz(buf):
    return zlib.decompressobj(16 + zlib.MAX_WBITS).decompress(buf)


def xz(buf):
    return lzma.LZMADecompressor().decompress(buf)


FORMATS = [("xz", b"\xfd7zXZ\x00", xz), ("gzip", b"\x1f\x8b\x08", gz)]


def find_payload(buf):
    for name, magic, fn in FORMATS:
        i = 0
        while True:
            i = buf.find(magic, i)
            if i < 0:
                break
            try:
                out = fn(buf[i:])
                if len(out) > MIN_SIZE:
                    return name, i, out
            except Exception:
                pass
            i += 1
    return None


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    data = open(sys.argv[1], "rb").read()
    kernel = find_payload(data)
    if not kernel:
        sys.exit("No se encontró el kernel comprimido dentro del bzImage")
    print(f"Kernel: {kernel[0]} en offset {kernel[1]}, {len(kernel[2])} bytes")
    rootfs = find_payload(kernel[2])
    if not rootfs:
        sys.exit("No se encontró el initramfs dentro del kernel")
    print(f"Initramfs: {rootfs[0]} en offset {rootfs[1]}, {len(rootfs[2])} bytes")
    if not rootfs[2].startswith(b"070701"):
        sys.exit("El initramfs extraído no es un cpio newc válido")
    open(sys.argv[2], "wb").write(rootfs[2])


if __name__ == "__main__":
    main()
