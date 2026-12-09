#!/usr/bin/env bash
# Build the patched oracle library and capture one trace per scenario name.
#
#   bash scripts/oracle/capture_all.sh stand_still walk_forward jump
#
# Each scenario runs on c1a0. Existing traces are replaced.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

bash "$ROOT/scripts/oracle/build_linux.sh" >/tmp/gr-oracle-build.log 2>&1 || {
    tail -25 /tmp/gr-oracle-build.log
    exit 1
}

for name in "$@"; do
    bash "$ROOT/scripts/oracle/capture_linux.sh" "$name" c1a0 "$name" 2>&1 | tail -2
done
