#!/usr/bin/env bash
# Builds engine + game (x86_64 by default), installs the staging tree and
# copies the game DLLs into place.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${1:-x86_64}"
JOBS="${JOBS:-$(nproc)}"

echo "== 1/4 Xash3D FWGS ($TARGET) =="
"$ROOT/scripts/build-xash3d.sh" "$TARGET"

echo "== 2/4 install engine into build/xash3d-stage =="
(
  cd "$ROOT/vendor/xash3d-fwgs"
  python3 ./waf install --destdir="$ROOT/build/xash3d-stage"
)

echo "== 3/4 hlsdk-portable ($TARGET) =="
(
  cd "$ROOT/vendor/hlsdk-portable"
  ARCH_FLAG="-8"; [ "$TARGET" = "i686" ] && ARCH_FLAG="-4"
  python3 ./waf configure -T release "$ARCH_FLAG"
  python3 ./waf build -j"$JOBS"
  python3 ./waf install --destdir="$ROOT/build/hlsdk-stage"
)

echo "== 4/4 copy game DLLs to assets/valve =="
SUF="_amd64"; [ "$TARGET" = "i686" ] && SUF=""
cp -v "$ROOT/build/hlsdk-stage/valve/dlls/hl${SUF}.so"          "$ROOT/assets/valve/dlls/"
cp -v "$ROOT/build/hlsdk-stage/valve/cl_dlls/client${SUF}.so"  "$ROOT/assets/valve/cl_dlls/"

echo "OK. Start with: scripts/run-game.sh"
