#!/usr/bin/env bash
# DEPRECATED: keyboard-driven capture through xdotool. Key events are not
# delivered reliably under Xvfb; use scripts/oracle/capture_scripted.sh, which
# injects the commands inside the game library instead.
#
# Capture one oracle movement trace from the original hlsdk-portable PM_Move.
#
# Run inside WSL (the Linux reference engine lives in build/xash3d-stage):
#
#   bash scripts/oracle/capture_linux.sh stand_still c1a0 stand_still
#
# The script swaps the patched hl_amd64.so into the user's asset copy, runs the
# client under Xvfb with a fixed host_framerate, drives one input pattern, and
# restores the previous library on exit. Output:
#   traces/raw/<name>.oracle.csv   (raw cmds + state, ignored by Git)
#
# The input timing is wall-clock; that is fine, because the hook records the
# exact usercmd stream. The Rust side replays those cmds, not the timing.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENGINE="${ENGINE:-$ROOT/build/xash3d-stage}"
ASSETS="${ASSETS:-$ROOT/assets}"
NAME="${1:?usage: capture_linux.sh <name> [map] [action]}"
MAP="${2:-c1a0}"
ACTION="${3:-stand_still}"

PATCHED="${PATCHED_HL_AMD64:-/tmp/gr-oracle-hlsdk/build/dlls/hl_amd64.so}"
TARGET="$ASSETS/valve/dlls/hl_amd64.so"
BACKUP="$ROOT/build/oracle/hl_amd64.so.orig"
OUT_DIR="$ROOT/traces/raw"
OUT="$OUT_DIR/$NAME.oracle.csv"
LOG_DIR="$ROOT/build/oracle"
DISP=":98"

if [ ! -f "$PATCHED" ]; then
    echo "capture: patched library not found: $PATCHED" >&2
    echo "capture: run scripts/oracle/build_linux.sh first" >&2
    exit 2
fi
mkdir -p "$OUT_DIR" "$LOG_DIR"
rm -f "$OUT"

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

Xvfb "$DISP" -screen 0 1024x600x24 +extension GLX +render -noreset >"$LOG_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 2

export DISPLAY="$DISP"
export XASH3D_BASEDIR="$ASSETS"
export LIBGL_ALWAYS_SOFTWARE=1
export GOLDRUST_ORACLE_PATH="$OUT"
export GOLDRUST_ORACLE_MAP="$MAP"

cd "$ENGINE"
timeout -k 5 180 ./xash3d -game valve -nosound -windowed -width 1024 -height 600 \
    +host_framerate 0.05 +map "$MAP" >"$LOG_DIR/client.log" 2>&1 &
GAME_PID=$!

focus() {
    local wid
    wid="$(xdotool search --name 'Half-Life' 2>/dev/null | head -1)"
    [ -n "$wid" ] && xdotool windowfocus "$wid" 2>/dev/null
    sleep 0.3
}

# Send one console command. More reliable than a key that a binding may miss.
console_cmd() {
    focus
    xdotool key --clearmodifiers grave 2>/dev/null; sleep 0.6
    xdotool type --delay 25 "$1" 2>/dev/null; xdotool key Return 2>/dev/null; sleep 0.4
    xdotool key --clearmodifiers grave 2>/dev/null; sleep 0.6
}

echo "capture: waiting for the first movement ticks on $MAP"
for _ in $(seq 1 120); do
    rows=$(grep -c -v '^#' "$OUT" 2>/dev/null || true)
    [ "${rows:-0}" -ge 10 ] && break
    kill -0 "$GAME_PID" 2>/dev/null || { echo "capture: client exited" >&2; break; }
    sleep 1
done
sleep 2

case "$ACTION" in
    stand_still)
        sleep 2
        ;;
    walk_forward)
        focus; xdotool keydown w 2>/dev/null; sleep 2; xdotool keyup w 2>/dev/null; sleep 1
        ;;
    walk_backward)
        focus; xdotool keydown s 2>/dev/null; sleep 2; xdotool keyup s 2>/dev/null; sleep 1
        ;;
    strafe)
        focus; xdotool keydown d 2>/dev/null; sleep 1; xdotool keyup d 2>/dev/null
        xdotool keydown a 2>/dev/null; sleep 1; xdotool keyup a 2>/dev/null; sleep 1
        ;;
    jump)
        sleep 2; focus
        xdotool keydown space 2>/dev/null; sleep 0.4; xdotool keyup space 2>/dev/null
        sleep 2
        ;;
    land)
        sleep 2; focus
        xdotool keydown space 2>/dev/null; sleep 0.4; xdotool keyup space 2>/dev/null
        sleep 3
        ;;
    wall)
        console_cmd "+forward"; sleep 4; console_cmd "-forward"; sleep 1
        ;;
    bhop)
        focus; xdotool keydown w 2>/dev/null
        for _ in $(seq 1 6); do xdotool key space 2>/dev/null; sleep 0.5; done
        xdotool keyup w 2>/dev/null; sleep 1
        ;;
    crouch)
        sleep 1
        console_cmd "+duck"; sleep 1.2; console_cmd "-duck"; sleep 1.2
        ;;
    *)
        echo "capture: unknown action $ACTION" >&2
        exit 2
        ;;
esac

echo "capture: quitting"
focus
xdotool key --clearmodifiers grave 2>/dev/null; sleep 0.8
xdotool type --delay 30 "quit" 2>/dev/null; xdotool key Return 2>/dev/null
sleep 3
kill -0 "$GAME_PID" 2>/dev/null && kill "$GAME_PID" 2>/dev/null
wait "$GAME_PID" 2>/dev/null

if [ -s "$OUT" ]; then
    rows="$(grep -c -v '^#' "$OUT" || true)"
    echo "capture: $OUT ($rows rows)"
else
    echo "capture: no trace written; see $LOG_DIR/client.log" >&2
    tail -20 "$LOG_DIR/client.log" >&2
    exit 1
fi
