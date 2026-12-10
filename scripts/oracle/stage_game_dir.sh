#!/usr/bin/env bash
# Stage an isolated game directory for oracle captures.
#
#   bash scripts/oracle/stage_game_dir.sh <patched hl_amd64.so>
#
# The staged directory is a symlink farm over the user's own `valve/` folder
# with these replacements:
#
#   config.cfg          parity/configs/oracle.cfg (clean, versioned)
#   userconfig.cfg,
#   autoexec.cfg,
#   server.cfg,
#   listenserver.cfg    removed
#   SAVE/               empty
#   dlls/hl_amd64.so    the patched oracle library (a real copy)
#
# Nothing is written to the original installation or to ASSETS: every file
# under the stage is either a symlink to a read-only source or a new file.
# The stage is rebuilt from scratch on each run, so it is reproducible.
#
# Environment: ASSETS (default <repo>/assets), STAGE (default
# <repo>/build/oracle/stage). Prints the stage path on the last line.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ASSETS="${ASSETS:-${HL_ASSETS_DIR:-$ROOT/assets}}"
STAGE="${STAGE:-$ROOT/build/oracle/stage}"
LIB="${1:?usage: stage_game_dir.sh <patched hl_amd64.so>}"

[ -d "$ASSETS/valve" ] || { echo "stage: no valve/ folder in $ASSETS" >&2; exit 2; }
[ -f "$LIB" ] || { echo "stage: $LIB does not exist" >&2; exit 2; }

# Only ever delete inside build/oracle.
case "$STAGE" in
    "$ROOT"/build/oracle/*) ;;
    *) echo "stage: refusing to use $STAGE (must be under $ROOT/build/oracle)" >&2; exit 2 ;;
esac

rm -rf "$STAGE"
mkdir -p "$STAGE/valve"
cp -rs "$(cd "$ASSETS/valve" && pwd)/." "$STAGE/valve/"

for name in config.cfg userconfig.cfg autoexec.cfg server.cfg listenserver.cfg game.cfg; do
    rm -f "$STAGE/valve/$name"
done
rm -rf "$STAGE/valve/SAVE" "$STAGE/valve/save"
mkdir -p "$STAGE/valve/SAVE" "$STAGE/valve/dlls"

cp "$ROOT/parity/configs/oracle.cfg" "$STAGE/valve/config.cfg"
rm -f "$STAGE/valve/dlls/hl_amd64.so"
cp "$LIB" "$STAGE/valve/dlls/hl_amd64.so"

echo "$STAGE"
