#!/usr/bin/env bash
# Turn every raw oracle capture into a v1 reference trace.
#
#   bash scripts/oracle/import_all.sh
#
# Input:  traces/raw/<name>.oracle.csv   (ignored by Git)
# Output: traces/reference/<name>.csv    (versioned)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="$ROOT/target/debug/hl-pmtrace"

cargo build --manifest-path "$ROOT/Cargo.toml" -p hl-physics --bin hl-pmtrace >/dev/null

shopt -s nullglob
for raw in "$ROOT"/traces/raw/*.oracle.csv; do
    name="$(basename "$raw" .oracle.csv)"
    "$BIN" import --oracle "$raw" --out "$ROOT/traces/reference/$name.csv"
done
