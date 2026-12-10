#!/usr/bin/env bash
# Capture one oracle trace with scripted, deterministic input.
#
#   bash scripts/oracle/capture_scripted.sh <scenario> [msec]
#
# No keyboard or mouse is simulated. The scenario in parity/escenarios/ is
# expanded into a command script (`hl-pmtrace script`); the patched game library
# feeds one scripted usercmd to every authoritative server-side PM_Move and the
# trace hook records what that PM_Move actually consumed. The capture ends when
# the script runs out: the library asks the engine to quit and writes
# `<script>.done`.
#
# Needs: Xvfb (the client still wants a GL window), the patched library from
# scripts/oracle/build_linux.sh, the Linux reference engine in build/xash3d-stage
# and the user's assets. Output: traces/raw/<scenario>.oracle.csv (ignored by
# Git); import it with scripts/oracle/import_all.sh.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
NAME="${1:?usage: capture_scripted.sh <scenario> [msec]}"
MSEC="${2:-50}"
ENGINE="${ENGINE:-$ROOT/build/xash3d-stage}"
PATCHED="${PATCHED_HL_AMD64:-/tmp/gr-oracle-hlsdk/build/dlls/hl_amd64.so}"
LOG_DIR="$ROOT/build/oracle"
SCENARIO="$ROOT/parity/escenarios/$NAME.scn"
SCRIPT="$LOG_DIR/$NAME.script.csv"
RAW="$ROOT/traces/raw/$NAME.oracle.csv"
DISP="${DISPLAY_NUM:-:98}"
TIMEOUT="${CAPTURE_TIMEOUT:-300}"

[ -f "$SCENARIO" ] || { echo "capture: no scenario $SCENARIO" >&2; exit 2; }
[ -x "$ENGINE/xash3d" ] || { echo "capture: no engine at $ENGINE (run scripts/build-xash3d.sh)" >&2; exit 2; }
command -v Xvfb >/dev/null || { echo "capture: Xvfb is not installed" >&2; exit 2; }

mkdir -p "$LOG_DIR" "$ROOT/traces/raw"
cargo build -q --manifest-path "$ROOT/Cargo.toml" -p hl-physics --bin hl-pmtrace || exit 1
PMTRACE="$ROOT/target/debug/hl-pmtrace"

MAP="$(sed -n 's/^map[[:space:]]\+//p' "$SCENARIO" | head -1)"
"$PMTRACE" script --scenario "$SCENARIO" --out "$SCRIPT" --msec "$MSEC" >/dev/null || exit 1

# Keep the exact input next to the traces: import_all.sh checks every capture
# against this copy before it imports it.
mkdir -p "$ROOT/traces/scripts"
cp "$SCRIPT" "$ROOT/traces/scripts/$NAME.oracle.csv"

STAGE="$(bash "$ROOT/scripts/oracle/stage_game_dir.sh" "$PATCHED" | tail -1)" || exit 1

rm -f "$RAW" "$SCRIPT.done"

cleanup() {
    [ -n "${GAME_PID:-}" ] && kill -9 "$GAME_PID" 2>/dev/null
    [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
}
trap cleanup EXIT

mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix 2>/dev/null || true
rm -f "/tmp/.X${DISP#:}-lock" "/tmp/.X11-unix/X${DISP#:}"
Xvfb "$DISP" -screen 0 1024x600x24 +extension GLX +render -noreset >"$LOG_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 2

export DISPLAY="$DISP"
export XASH3D_BASEDIR="$STAGE"
export LIBGL_ALWAYS_SOFTWARE=1
export GOLDRUST_ORACLE_SCRIPT="$SCRIPT"
export GOLDRUST_ORACLE_PATH="$RAW"
export GOLDRUST_ORACLE_MAP="$MAP"

cd "$ENGINE" || exit 1
./xash3d -game valve -nosound -nointro -nowriteconfig -windowed -width 1024 -height 600 \
    +host_framerate 0.05 +map "$MAP" >"$LOG_DIR/client.log" 2>&1 &
GAME_PID=$!

echo "capture: $NAME on $MAP, $(grep -vc '^#' "$SCRIPT") scripted commands of $MSEC ms"
waited=0
while [ ! -f "$SCRIPT.done" ]; do
    kill -0 "$GAME_PID" 2>/dev/null || break
    [ "$waited" -ge "$TIMEOUT" ] && { echo "capture: timed out after ${TIMEOUT}s" >&2; break; }
    sleep 1
    waited=$((waited + 1))
done
sleep 2
kill "$GAME_PID" 2>/dev/null
wait "$GAME_PID" 2>/dev/null

if [ ! -f "$SCRIPT.done" ]; then
    echo "capture: the script did not finish; see $LOG_DIR/client.log" >&2
    tail -20 "$LOG_DIR/client.log" >&2
    exit 1
fi

# The proof that matters: the original PM_Move consumed the scripted commands.
"$PMTRACE" verify-input --script "$SCRIPT" --oracle "$RAW" || exit 1
echo "capture: $RAW"
