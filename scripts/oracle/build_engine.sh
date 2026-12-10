#!/usr/bin/env bash
# Build the instrumented reference engine from a *copy* of vendor/xash3d-fwgs.
#
# Run inside WSL:
#   bash scripts/oracle/build_engine.sh
#
# Output: build/oracle/xash3d-inject/{xash3d,libxash.so,...}
# vendor/ is never modified. The hook is patches/0002-oracle-cmd-inject.patch,
# applied by scripts/oracle/patch_sv_pmove.py.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$ROOT/vendor/xash3d-fwgs"
# /tmp in this WSL image contains read-only leftovers, so the work tree lives
# under build/ (ignored by Git) and survives a WSL restart.
TREE="${ORACLE_ENGINE_TREE:-/tmp/gr-oracle-engine-tree}"
STAGE="${ORACLE_ENGINE_STAGE:-$ROOT/build/oracle/xash3d-inject}"
JOBS="${JOBS:-$(nproc)}"

rm -rf "$TREE" "$STAGE"
mkdir -p "$TREE" "$STAGE"
(
    cd "$SRC"
    tar cf - --exclude=build --exclude=.git . | (cd "$TREE" && tar xf -)
)

python3 "$ROOT/scripts/oracle/patch_sv_pmove.py" "$TREE/engine/server/sv_pmove.c"

(
    cd "$TREE"
    python3 ./waf configure -T release -8 --enable-dedicated >"$ROOT/build/oracle/engine-configure.log" 2>&1 ||
        { tail -30 "$ROOT/build/oracle/engine-configure.log"; exit 1; }
    python3 ./waf build -j"$JOBS"
    python3 ./waf install --destdir="$STAGE"
)

ls -l "$STAGE/xash3d"
