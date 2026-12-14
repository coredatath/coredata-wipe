#!/bin/bash
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Arma el instalador de Windows.
# Uso: construir_instalador.sh <carpeta_con_exes> <paquete_de_arranque> [version]
set -euo pipefail
# Las rutas se resuelven antes de cambiar de carpeta
BIN=$(realpath "$1"); PAQ=$(realpath "$2")
cd "$(dirname "$0")"
RAIZ=$(realpath ..)
VER=${3:-$(sed -n 's/^version = "\(.*\)"/\1/p' "$RAIZ/Cargo.toml" | head -1)}
rm -rf bin arranque Licencias salida; mkdir -p bin salida Licencias/terceros Licencias/fuentes
cp "$BIN/CoreDataWipe.exe" "$BIN/coredata-wipe.exe" bin/
cp -r "$PAQ" arranque

# Licencias: la del proyecto, avisos de terceros, textos de terceros y fuentes del paquete de arranque
cp "$RAIZ/LICENSE" Licencias/LICENSE.txt
cp "$RAIZ/THIRD_PARTY_NOTICES.md" Licencias/
cp "$RAIZ"/licenses/* Licencias/terceros/
mkdir -p Licencias/fuentes/arranque
cp -r "$RAIZ"/boot/construir_arranque.sh "$RAIZ"/boot/extraer_rootfs.py "$RAIZ"/boot/overlay Licencias/fuentes/arranque/
cp "$PAQ/VERSIONES.txt" Licencias/fuentes/
if command -v cargo >/dev/null; then
  { echo "Componentes de Rust incluidos en CoreDataWipe.exe y coredata-wipe.exe (nombre, versión, licencia)"; echo
    for p in coredata-wipe-gui coredata-wipe; do
      (cd "$RAIZ" && cargo tree -q -p "$p" --target x86_64-pc-windows-gnu -e normal --prefix none -f "{p} | {l}")
    done | grep -v "^coredata-wipe" | sed 's/ (\*)//; s/ (proc-macro)//' | sort -u; } > Licencias/terceros/componentes_rust.txt
fi

makensis -V2 -DVERSION="$VER" instalador.nsi
rm -rf bin arranque Licencias
ls -la salida
