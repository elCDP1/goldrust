#!/usr/bin/env bash
# Build the oracle engine and game library once, then capture each scenario.
# Runs inside WSL; capture_all.sh calls it.
#
#   bash scripts/oracle/capture_batch.sh stand_still walk_forward
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

bash "$ROOT/scripts/oracle/build_linux.sh" >/tmp/gr-oracle-build.log 2>&1 || {
    tail -20 /tmp/gr-oracle-build.log
    exit 1
}
bash "$ROOT/scripts/oracle/build_engine.sh" >/tmp/gr-oracle-engine.log 2>&1 || {
    tail -20 /tmp/gr-oracle-engine.log
    exit 1
}

status=0
for name in "$@"; do
    if bash "$ROOT/scripts/oracle/capture_linux.sh" "$name" c1a0 2>&1 | tail -3; then
        :
    else
        echo "capture: $name FAILED"
        status=1
    fi
done
exit "$status"
