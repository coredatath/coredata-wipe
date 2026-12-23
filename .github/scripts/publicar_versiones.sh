#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Crea la etiqueta vX.Y.Z y la publicación de GitHub de cada versión que está en
# el historial como un commit "Release X.Y.Z: …", con sus notas tomadas de
# CHANGELOG.md. No toca las etiquetas ni las publicaciones que ya existen.
# Solo la versión más nueva queda marcada como la última ("latest").
#
# Uso: publicar_versiones.sh [--simular]
#   --simular  muestra lo que haría sin crear nada (no necesita GH_TOKEN).
# Variables: GITHUB_REPOSITORY (dueño/repositorio), GH_TOKEN, y GITHUB_OUTPUT
# (si existe, recibe "ultima=vX.Y.Z" y "ultima_sha=<commit>").
set -euo pipefail

SIMULAR=0
[[ "${1:-}" == "--simular" ]] && SIMULAR=1
REPO="${GITHUB_REPOSITORY:-coredatath/coredata-wipe}"
CHANGELOG="${CHANGELOG:-CHANGELOG.md}"

# Versión → commit (el más reciente con ese mensaje), de la más antigua a la más nueva
declare -A COMMIT
ORDEN=()
while read -r sha asunto; do
  if [[ "$asunto" =~ ^Release\ ([0-9]+\.[0-9]+\.[0-9]+): ]]; then
    v="${BASH_REMATCH[1]}"
    if [[ -z "${COMMIT[$v]:-}" ]]; then
      COMMIT[$v]="$sha"
      ORDEN+=("$v")
    fi
  fi
done < <(git log --first-parent --format='%H %s' HEAD; git log --format='%H %s' HEAD)

if [[ ${#ORDEN[@]} -eq 0 ]]; then
  echo "No hay commits 'Release X.Y.Z:' en el historial." >&2
  exit 1
fi
mapfile -t ORDEN < <(printf '%s\n' "${ORDEN[@]}" | sort -u -V)
ULTIMA="${ORDEN[-1]}"

# La versión más nueva se etiqueta en la punta de la rama, si la rama sigue en
# esa versión: así incluye los arreglos de CI o de pruebas que se hicieron
# después del commit "Release", y sus workflows son los actuales (el token
# automático de Actions puede etiquetarla).
VERSION_HEAD=$(git show HEAD:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p' | head -1)
if [[ "$VERSION_HEAD" == "$ULTIMA" ]]; then
  COMMIT[$ULTIMA]=$(git rev-parse HEAD)
fi

notas() { # notas <versión> <commit>
  local v="$1" sha="$2" fecha
  fecha=$(grep -m1 -E "^## \[$v\] - " "$CHANGELOG" | sed -E 's/.* - //')
  echo "Version date: ${fecha:-see the changelog}. Commit: $sha."
  echo
  awk -v v="$v" '
    $0 ~ "^## \\[" v "\\]" { dentro = 1; next }
    dentro && /^## \[/ { exit }
    dentro { print }
  ' "$CHANGELOG"
  echo
  if [[ "$v" == "$ULTIMA" ]]; then
    echo "Download \`CoreDataWipe-$v-setup.exe\` and check it against \`SHA256SUMS\`. \`sources-gpl-v$v.tar\` holds the exact source code of the GPL components bundled in the installer."
  else
    echo "This release records the source code of version $v (see the archives below). It has no installer attached; download the latest release instead."
  fi
  echo
  # Marca que release.yml reconoce para no compilar de nuevo (con RELEASE_TOKEN,
  # publicar sí dispara release.yml; los archivos los adjunta publish-releases).
  echo "<!-- publish-releases -->"
  echo "The whole project history, with the decisions and tests behind each version, is in [docs/HISTORY.md](https://github.com/$REPO/blob/main/docs/HISTORY.md) and [CHANGELOG.md](https://github.com/$REPO/blob/main/CHANGELOG.md)."
}

# De la más nueva a la más antigua, para que la última quede publicada aunque
# falle alguna anterior.
FALLAN=()
for ((i = ${#ORDEN[@]} - 1; i >= 0; i--)); do
  v="${ORDEN[$i]}"
  tag="v$v"
  sha="${COMMIT[$v]}"
  latest=false
  [[ "$v" == "$ULTIMA" ]] && latest=true
  if [[ $SIMULAR -eq 1 ]]; then
    echo "== $tag → $sha $( [[ $latest == true ]] && echo '(latest)')"
    notas "$v" "$sha" | sed 's/^/   /'
    continue
  fi
  if gh release view "$tag" --repo "$REPO" >/dev/null 2>&1; then
    echo "$tag: la publicación ya existe"
    continue
  fi
  notas "$v" "$sha" > notas.md
  # La API de publicaciones crea la etiqueta en el commit indicado si aún no existe.
  if gh release create "$tag" --repo "$REPO" --target "$sha" \
      --title "CoreData Wipe $v" --notes-file notas.md --latest="$latest"; then
    echo "$tag: publicación creada en $sha"
  else
    echo "::error::$tag: no se pudo crear la etiqueta o la publicación"
    FALLAN+=("$tag")
  fi
done

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "ultima=v$ULTIMA" >> "$GITHUB_OUTPUT"
  echo "ultima_sha=${COMMIT[$ULTIMA]}" >> "$GITHUB_OUTPUT"
fi

if [[ ${#FALLAN[@]} -gt 0 ]]; then
  echo "::warning::No se publicaron: ${FALLAN[*]}. El token automático de Actions no puede crear etiquetas en commits cuyos workflows son distintos de los actuales. Cree el secreto RELEASE_TOKEN (ver docs/BUILDING.md) y vuelva a ejecutar este workflow."
  # Solo es un fallo si no quedó publicada la versión más nueva.
  for t in "${FALLAN[@]}"; do
    [[ "$t" == "v$ULTIMA" ]] && exit 1
  done
fi
exit 0
