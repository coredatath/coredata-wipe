#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Descarga el código fuente exacto de los componentes GPL que lleva el
# instalador y lo empaqueta en fuentes-gpl.tar, con un índice SHA-256.
# Las versiones deben coincidir con THIRD_PARTY_NOTICES.md y con
# boot/construir_arranque.sh.
#
# Ojo con los paquetes firmados de Debian: la versión del paquete FUENTE no
# es la del binario. linux-image-6.12.117+deb13-amd64 se publica como
# 6.12.117-1, pero sale del fuente linux-signed-amd64 6.12.117+1.
set -euo pipefail

# paquete fuente | versión del fuente
PAQUETES=(
  "shim 16.1-2~deb13u1"
  "shim-signed 1.51~1+deb13u1"
  "grub2 2.12-9+deb13u4"
  "grub-efi-amd64-signed 1+2.12+9+deb13u4"
  "linux 6.12.117-1"
  "linux-signed-amd64 6.12.117+1"
)
SHREDOS_TAG="v2025.11_32_x86-64_0.43.1"

DESTINO="${1:-fuentes}"
mkdir -p "$DESTINO"
cd "$DESTINO"

# Carpeta del pool de Debian: "libfoo" → "libf", el resto → primera letra
carpeta_pool() { [[ "$1" == lib* ]] && echo "${1:0:4}" || echo "${1:0:1}"; }

descargar() { # descargar <paquete> <versión>
  local paquete="$1" version="$2" dsc="${1}_${2#*:}.dsc"
  # 1) pull-debian-source (Launchpad y snapshot.debian.org)
  if pull-debian-source --download-only "$paquete" "$version"; then
    [[ -f "$dsc" ]] && return 0
  fi
  # 2) Directamente del pool de Debian
  echo "::warning::pull-debian-source no trajo $paquete $version; se intenta en deb.debian.org"
  dget --download-only --allow-unauthenticated \
    "https://deb.debian.org/debian/pool/main/$(carpeta_pool "$paquete")/$paquete/$dsc" \
    && [[ -f "$dsc" ]]
}

FALLAN=()
for p in "${PAQUETES[@]}"; do
  read -r paquete version <<<"$p"
  echo "::group::$paquete $version"
  if descargar "$paquete" "$version"; then
    # Comprueba tamaños y sumas de cada archivo listado en el .dsc
    if ! dscverify --no-sig-check "${paquete}_${version#*:}.dsc"; then
      FALLAN+=("$paquete $version (sumas del .dsc)")
    fi
  else
    FALLAN+=("$paquete $version")
  fi
  echo "::endgroup::"
done

echo "::group::ShredOS $SHREDOS_TAG"
if ! curl -fsSL --retry 3 -o "shredos-${SHREDOS_TAG}.tar.gz" \
    "https://github.com/PartialVolume/shredos.x86_64/archive/refs/tags/${SHREDOS_TAG}.tar.gz"; then
  FALLAN+=("ShredOS $SHREDOS_TAG")
fi
echo "::endgroup::"

if [[ ${#FALLAN[@]} -gt 0 ]]; then
  for f in "${FALLAN[@]}"; do echo "::error::No se pudo descargar: $f"; done
  exit 1
fi

sha256sum -- * > SHA256SUMS
cat SHA256SUMS
cd ..
tar -cf fuentes-gpl.tar "$DESTINO"
ls -l fuentes-gpl.tar
