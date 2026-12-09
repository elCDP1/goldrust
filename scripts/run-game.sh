#!/usr/bin/env bash
# Starts Half-Life with the compiled engine and the local assets.
# Usage: scripts/run-game.sh [extra xash3d arguments]
#   e.g. scripts/run-game.sh +map c1a0
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export XASH3D_BASEDIR="$ROOT/assets"
cd "$ROOT/build/xash3d-stage"
exec ./xash3d -game valve -dev 1 "$@"
