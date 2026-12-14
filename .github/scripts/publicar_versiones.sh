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
  echo "The whole project history, with the decisions and tests behind each version, is in [docs/HISTORY.md](https://github.com/$REPO/blob/main/docs/HISTORY.md) and [CHANGELOG.md](https://github.com/$REPO/blob/main/CHANGELOG.md)."
}

for v in "${ORDEN[@]}"; do
  tag="v$v"
  sha="${COMMIT[$v]}"
  if [[ $SIMULAR -eq 1 ]]; then
    echo "== $tag → $sha $( [[ $v == "$ULTIMA" ]] && echo '(latest)')"
    notas "$v" "$sha" | sed 's/^/   /'
    continue
  fi
  if gh api "repos/$REPO/git/ref/tags/$tag" >/dev/null 2>&1; then
    echo "$tag: la etiqueta ya existe"
  else
    gh api "repos/$REPO/git/refs" -f ref="refs/tags/$tag" -f sha="$sha" >/dev/null
    echo "$tag: etiqueta creada en $sha"
  fi
  if gh release view "$tag" --repo "$REPO" >/dev/null 2>&1; then
    echo "$tag: la publicación ya existe"
  else
    notas "$v" "$sha" > notas.md
    latest=false
    [[ "$v" == "$ULTIMA" ]] && latest=true
    gh release create "$tag" --repo "$REPO" --verify-tag \
      --title "CoreData Wipe $v" --notes-file notas.md --latest="$latest"
    echo "$tag: publicación creada"
  fi
done

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "ultima=v$ULTIMA" >> "$GITHUB_OUTPUT"
  echo "ultima_sha=${COMMIT[$ULTIMA]}" >> "$GITHUB_OUTPUT"
fi
