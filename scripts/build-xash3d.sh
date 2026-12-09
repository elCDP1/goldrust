#!/usr/bin/env bash
# Compila Xash3D FWGS. Uso: scripts/build-xash3d.sh [x86_64|i686]
# Por defecto x86_64 (el i686 Linux requiere multilib completo; ver docs/fase1.md).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/vendor/xash3d-fwgs"
JOBS="${JOBS:-$(nproc)}"
TARGET="${1:-x86_64}"

case "$TARGET" in
  x86_64) ARCH_FLAG="-8" ;;
  i686)   ARCH_FLAG="-4" ;;
  *) echo "uso: $0 [x86_64|i686]" >&2; exit 2 ;;
esac

cd "$SRC"
echo "== configure ($TARGET) =="
python3 ./waf configure -T release "$ARCH_FLAG" --enable-dedicated
echo "== build (-j$JOBS) =="
python3 ./waf build -j"$JOBS"

echo "== artefactos =="
ls -lh build/xash3d 2>/dev/null || ls -lh build 2>/dev/null | head -30
