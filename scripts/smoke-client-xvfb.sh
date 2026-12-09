#!/usr/bin/env bash
# Prueba E2E del cliente en Xvfb (headless) usando comandos de consola.
# Verifica: carga de mapa, guardar, cargar, movimiento (+forward), disparo (+attack).
# Salidas en analysis/smoke-client/ (ignorado por git).
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENGINE="$ROOT/build/xash3d-stage"
ASSETS="$ROOT/assets"
OUT="$ROOT/analysis/smoke-client"
DISP=":99"
MAP="${1:-c1a0}"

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

export DISPLAY="$DISP"
export XASH3D_BASEDIR="$ASSETS"
export LIBGL_ALWAYS_SOFTWARE=1

cd "$ENGINE"
timeout -k 5 240 ./xash3d -game valve -dev 2 -nosound -windowed -width 1024 -height 600 \
  +map "$MAP" >"$OUT/client.log" 2>&1 &
GAME_PID=$!

WID=""
refocus() {
  WID="$(xdotool search --name 'Half-Life' 2>/dev/null | head -1)"
  [ -n "$WID" ] && xdotool windowfocus "$WID" 2>/dev/null
  sleep 0.3
}
send() { refocus; xdotool type --delay 25 "$1" 2>/dev/null; xdotool key Return 2>/dev/null; sleep "${2:-1}"; }

echo "esperando carga de $MAP..."
for _ in $(seq 1 120); do
  grep -q "level loaded" "$OUT/client.log" && break
  kill -0 "$GAME_PID" 2>/dev/null || { echo "el cliente termino"; break; }
  sleep 1
done
sleep 4
refocus
import -window root "$OUT/01-map-loaded.png" 2>/dev/null

echo "== consola: showpos + save =="
refocus; xdotool key --clearmodifiers grave 2>/dev/null; sleep 1
send "cl_showpos 1" 1
send "save autotest" 6

echo "== load =="
send "load autotest" 15

echo "== movimiento y disparo =="
send "+forward" 2
send "-forward" 1
send "+attack" 1
send "-attack" 1
send "save autotest2" 6
import -window root "$OUT/02-console.png" 2>/dev/null

echo "== cerrar consola y capturar =="
refocus; xdotool key --clearmodifiers grave 2>/dev/null; sleep 2
import -window root "$OUT/03-after-move.png" 2>/dev/null

echo "== salir =="
refocus; xdotool key --clearmodifiers grave 2>/dev/null; sleep 1
send "quit" 5
sleep 2
kill -0 "$GAME_PID" 2>/dev/null && kill "$GAME_PID" 2>/dev/null
wait "$GAME_PID" 2>/dev/null

echo "== hechos =="
grep -aE "^\[.*\] >(save|load|\+forward|\+attack|quit)|Saving game|Loading game from save/autotest|Unknown command" "$OUT/client.log" | sed 's/\x1b\[[0-9;]*m//g' | tail -25
echo "capturas:"; ls -1 "$OUT"/*.png 2>/dev/null
