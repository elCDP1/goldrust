#!/usr/bin/env bash
# Capture one oracle movement trace from the original server-side PM_Move.
#
#   bash scripts/oracle/capture_linux.sh jump [c1a0]
#
# The instrumented reference engine (`build/oracle/xash3d-inject`) replaces the
# usercmd of every authoritative move with the next row of a script generated
# from `parity/escenarios/<name>.scn`. No keyboard or window input is used.
# `GOLDRUST_ORACLE_SCRIPT` turns the injector on; the hook in the game library
# (`hl_amd64.so`) records the tick. Output:
#   traces/raw/<name>.oracle.csv   raw cmds + state (ignored by Git)
#   traces/scripts/<name>.oracle.csv   the input that was asked for
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENGINE="${ENGINE:-$ROOT/build/oracle/xash3d-inject}"
ASSETS="${ASSETS:-$ROOT/assets}"
NAME="${1:?usage: capture_linux.sh <name> [map]}"
SCENARIO="$ROOT/parity/escenarios/$NAME.scn"
MAP="${2:-c1a0}"

PATCHED="${PATCHED_HL_AMD64:-/tmp/gr-oracle-hlsdk/build/dlls/hl_amd64.so}"
TARGET="$ASSETS/valve/dlls/hl_amd64.so"
BACKUP="$ROOT/build/oracle/hl_amd64.so.orig"
OUT="$ROOT/traces/raw/$NAME.oracle.csv"
SCRIPT="$ROOT/traces/scripts/$NAME.oracle.csv"
DONE="$ROOT/build/oracle/$NAME.done"
LOG="$ROOT/build/oracle/client.log"
DISP=":98"

for file in "$PATCHED" "$SCENARIO" "$ENGINE/xash3d"; do
    if [ ! -e "$file" ]; then
        echo "capture: missing $file" >&2
        echo "capture: run scripts/oracle/build_linux.sh and build_engine.sh" >&2
        exit 2
    fi
done

mkdir -p "$ROOT/traces/raw" "$ROOT/traces/scripts" "$ROOT/build/oracle"
rm -f "$OUT" "$DONE"

# The script is the scenario, expanded on the Rust side by
# `hl-pmtrace script`. This runs inside WSL, so the Windows binary cannot
# regenerate it here; capture_all.sh does that before the capture.
if [ ! -f "$SCRIPT" ]; then
    echo "capture: missing $SCRIPT" >&2
    echo "capture: run hl-pmtrace script --scenario $SCENARIO --out $SCRIPT" >&2
    exit 2
fi
wanted=$(( $(grep -c -v '^#' "$SCRIPT") - 1 ))
[ "$wanted" -gt 0 ] || { echo "capture: $SCRIPT has no commands" >&2; exit 2; }

[ -f "$BACKUP" ] || cp "$TARGET" "$BACKUP"

cleanup() {
    [ -n "${GAME_PID:-}" ] && kill -9 "$GAME_PID" 2>/dev/null
    [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
    cp "$BACKUP" "$TARGET"
}
trap cleanup EXIT

cp "$PATCHED" "$TARGET"

# A fresh WSL /tmp loses the X socket directory permissions.
mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix
rm -f "/tmp/.X${DISP#:}-lock" "/tmp/.X11-unix/X${DISP#:}"

# A capture that was killed can leave its X server and its lock behind.
pkill -x Xvfb >/dev/null 2>&1
sleep 0.5

# The WSL /tmp can hold a stale, read-only X11 socket directory, so the
# display is served over TCP on loopback instead of a unix socket.
Xvfb "$DISP" -listen tcp -ac -screen 0 1024x600x24 +extension GLX +render -noreset \
    >"$ROOT/build/oracle/xvfb.log" 2>&1 &
XVFB_PID=$!
port=$(( 6000 + ${DISP#:} ))
for _ in $(seq 1 20); do
    (exec 3<>/dev/tcp/127.0.0.1/$port) 2>/dev/null && { exec 3>&-; break; }
    sleep 0.25
done
if ! (exec 3<>/dev/tcp/127.0.0.1/$port) 2>/dev/null; then
    echo "capture: Xvfb did not listen on port $port" >&2
    tail -5 "$ROOT/build/oracle/xvfb.log" >&2
    exit 1
fi
exec 3>&-

export DISPLAY="127.0.0.1:$(( 6000 + ${DISP#:} ))"
export XASH3D_BASEDIR="$ASSETS"
export LIBGL_ALWAYS_SOFTWARE=1
export GOLDRUST_ORACLE_PATH="$OUT"
export GOLDRUST_ORACLE_MAP="$MAP"
export GOLDRUST_ORACLE_SCRIPT="$SCRIPT"
export GOLDRUST_ORACLE_DONE="$DONE"

cd "$ENGINE" || exit 2
timeout -k 5 300 ./xash3d -game valve -nosound -windowed -width 1024 -height 600 \
    +host_framerate 0.05 +map "$MAP" >"$LOG" 2>&1 &
GAME_PID=$!

echo "capture: $NAME on $MAP, $wanted commands"
for _ in $(seq 1 150); do
    [ -f "$DONE" ] && break
    kill -0 "$GAME_PID" 2>/dev/null || { echo "capture: client exited early" >&2; break; }
    sleep 1
done

if [ ! -f "$DONE" ]; then
    echo "capture: the script was not consumed; see $LOG" >&2
    tail -15 "$LOG" >&2
    exit 1
fi

consumed="$(sed -n 's/^consumed=//p' "$DONE")"
rows="$(sed -n 's/^rows=//p' "$DONE")"
echo "capture: consumed ${consumed:-?} of ${rows:-?} commands"
[ "${consumed:-0}" = "$wanted" ] || {
    echo "capture: the server consumed $consumed commands, the script has $wanted" >&2
    exit 1
}

# The client still has to quit cleanly so the hook flushes the trace.
sleep 1
kill "$GAME_PID" 2>/dev/null
wait "$GAME_PID" 2>/dev/null

if [ -s "$OUT" ]; then
    ticks=$(( $(grep -c -v '^#' "$OUT") - 1 ))
    echo "capture: $OUT ($ticks ticks)"
else
    echo "capture: no trace written; see $LOG" >&2
    tail -15 "$LOG" >&2
    exit 1
fi
