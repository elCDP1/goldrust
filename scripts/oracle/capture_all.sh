#!/usr/bin/env bash
# Build the patched oracle library and capture one trace per scenario name.
#
#   bash scripts/oracle/capture_all.sh stand_still walk_forward jump
#
# Each scenario runs with scripted input (capture_scripted.sh) on the map named
# in its .scn file. Existing raw traces are replaced.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

bash "$ROOT/scripts/oracle/build_linux.sh" >/tmp/gr-oracle-build.log 2>&1 || {
    tail -25 /tmp/gr-oracle-build.log
    exit 1
}

for name in "$@"; do
    bash "$ROOT/scripts/oracle/capture_scripted.sh" "$name" 2>&1 | tail -3
done
