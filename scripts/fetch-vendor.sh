#!/usr/bin/env bash
# Sincroniza los repos de referencia en vendor/ y anota el commit exacto.
#
# - No descarga assets de Valve (eso lo aporta el usuario).
# - No modifica el contenido de vendor/: solo hace checkout del commit fijado
#   por el submódulo.
# - Escribe docs/vendor-pins.md con hash, fecha y remoto de cada repo.

set -euo pipefail

cd "$(dirname "$0")/.."

out="docs/vendor-pins.md"

echo "Sincronizando submódulos de vendor/ ..."
git submodule sync --recursive
git submodule update --init --recursive

{
    echo "# Vendor pins"
    echo
    echo "Commits exactos de los repos de referencia. Generado por"
    echo "\`scripts/fetch-vendor.sh\`; no editar a mano."
    echo
    echo "| Repo | Commit | Fecha | Remoto |"
    echo "|---|---|---|---|"
} > "$out.tmp"

for dir in vendor/*/; do
    [ -d "$dir/.git" ] || [ -f "$dir/.git" ] || continue
    name="$(basename "$dir")"
    commit="$(git -C "$dir" rev-parse HEAD)"
    date="$(git -C "$dir" show -s --format=%cs HEAD)"
    remote="$(git -C "$dir" remote get-url origin 2>/dev/null || echo 'sin remoto')"
    echo "| \`$name\` | \`$commit\` | $date | $remote |" >> "$out.tmp"
done

{
    echo
    echo "Generado: $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
} >> "$out.tmp"

mv "$out.tmp" "$out"
echo "Escrito $out."
cat "$out"
