#!/usr/bin/env bash
# Build the patched oracle game library from a *copy* of hlsdk-portable.
#
# Run inside WSL:
#   bash scripts/oracle/build_linux.sh
#
# Output: /tmp/gr-oracle-hlsdk/build/dlls/hl_amd64.so
# The vendor tree is never modified. The patch is
# patches/0001-oracle-pmove-trace.patch (trace hook) and
# patches/0002-oracle-cmd-injection.patch (scripted input), applied by
# scripts/oracle/patch_pm_shared.py and scripts/oracle/patch_cmdstart.py.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$ROOT/vendor/hlsdk-portable"
TREE="${ORACLE_TREE:-/tmp/gr-oracle-hlsdk}"

rm -rf "$TREE"
mkdir -p "$TREE"
(
    cd "$SRC"
    tar cf - --exclude=build --exclude=.git . | (cd "$TREE" && tar xf -)
)

python3 "$ROOT/scripts/oracle/patch_pm_shared.py" "$TREE/pm_shared/pm_shared.c"
python3 "$ROOT/scripts/oracle/patch_cmdstart.py" "$TREE"

(
    cd "$TREE"
    python3 ./waf configure -T release -8
    python3 ./waf build -j"$(nproc)"
)

ls -l "$TREE/build/dlls/hl_amd64.so"
