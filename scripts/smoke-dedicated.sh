#!/usr/bin/env bash
# Arranca el servidor dedicado de Xash3D, carga un mapa, guarda y carga partida.
# Uso: scripts/smoke-dedicated.sh [mapa]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENGINE="$ROOT/build/xash3d-stage"
ASSETS="$ROOT/assets"
MAP="${1:-c1a0}"

cd "$ENGINE"
export XASH3D_BASEDIR="$ASSETS"

{
  echo "map $MAP"
  sleep 5
  echo "status"
  sleep 1
  echo "save smoke-test"
  sleep 3
  echo "load smoke-test"
  sleep 3
  echo "quit"
} | timeout 60 ./xash3d -dedicated -game valve -dev 2 2>&1
