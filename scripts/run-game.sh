#!/usr/bin/env bash
# Lanza Half-Life con el motor compilado y los assets locales.
# Uso: scripts/run-game.sh [args extra para xash3d]
#   p.ej. scripts/run-game.sh +map c1a0
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export XASH3D_BASEDIR="$ROOT/assets"
cd "$ROOT/build/xash3d-stage"
exec ./xash3d -game valve -dev 1 "$@"
