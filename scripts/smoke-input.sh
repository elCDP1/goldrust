#!/usr/bin/env bash
# Prueba de entrada: caminar, obtener armas (impulse 101) y disparar.
# Salidas en analysis/smoke-input/ (ignorado por git).
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENGINE="$ROOT/build/xash3d-stage"
ASSETS="$ROOT/assets"
OUT="$ROOT/analysis/smoke-input"
DISP=":98"
MAP="${1:-c1a1}"

mkdir -p "$OUT"
rm -f "$OUT"/*.png

cleanup() {
  [ -n "${GAME_PID:-}" ] && kill -9 "$GAME_PID" 2>/dev/null
  [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
}
trap cleanup EXIT

Xvfb "$DISP" -screen 0 1280x720x24 +extension GLX +render -noreset >"$OUT/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 2

export DISPLAY="$DISP" XASH3D_BASEDIR="$ASSETS" LIBGL_ALWAYS_SOFTWARE=1
cd "$ENGINE"
timeout -k 5 220 ./xash3d -game valve -dev 2 -nosound -windowed -width 1280 -height 720 \
  +cl_showpos 1 +map "$MAP" >"$OUT/client.log" 2>&1 &
GAME_PID=$!

focus() {
  WID="$(xdotool search --name 'Half-Life' 2>/dev/null | head -1)"
  [ -n "$WID" ] && xdotool windowfocus "$WID" 2>/dev/null
  sleep 0.4
}
console() { focus; xdotool key --clearmodifiers grave 2>/dev/null; sleep 0.8; }
send() { focus; xdotool type --delay 25 "$1" 2>/dev/null; xdotool key Return 2>/dev/null; sleep "${2:-1}"; }

for _ in $(seq 1 120); do
  grep -q "level loaded" "$OUT/client.log" && break
  kill -0 "$GAME_PID" 2>/dev/null || break
  sleep 1
done
sleep 25
focus
import -window root "$OUT/01-before.png" 2>/dev/null

echo "== caminar =="
focus; xdotool keydown w; sleep 1.2; xdotool keyup w; sleep 1.5
import -window root "$OUT/02-after-walk.png" 2>/dev/null

echo "== armas (sv_cheats 1; impulse 101) =="
console
send "sv_cheats 1" 1
send "impulse 101" 2
focus; xdotool key --clearmodifiers grave 2>/dev/null; sleep 1.5
import -window root "$OUT/03-armed.png" 2>/dev/null

echo "== seleccionar pistola (2) =="
focus; xdotool key 2; sleep 6
import -window root "$OUT/03b-pistol.png" 2>/dev/null

echo "== disparar x3 =="
focus; xdotool click --repeat 3 --delay 700 1; sleep 1
import -window root "$OUT/04-shot-flash.png" 2>/dev/null
sleep 2
import -window root "$OUT/05-after-shot.png" 2>/dev/null

echo "capturas:"; ls -1 "$OUT"/*.png
