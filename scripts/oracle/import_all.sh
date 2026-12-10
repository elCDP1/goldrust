#!/usr/bin/env bash
# Turn every raw oracle capture into a v1 reference trace.
#
#   bash scripts/oracle/import_all.sh
#
# Input:  traces/raw/<name>.oracle.csv       (ignored by Git)
#         traces/scripts/<name>.oracle.csv   (the input that was asked for)
# Output: traces/reference/<name>.csv        (versioned)
#
# Each capture is checked against its script first: the server must have
# consumed every command exactly once. A capture that fails the check is not
# imported.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="$ROOT/target/debug/hl-pmtrace"

cargo build --manifest-path "$ROOT/Cargo.toml" -p hl-physics --bin hl-pmtrace >/dev/null

shopt -s nullglob
for raw in "$ROOT"/traces/raw/*.oracle.csv; do
    name="$(basename "$raw" .oracle.csv)"
    script="$ROOT/traces/scripts/$name.oracle.csv"

    if [ ! -f "$script" ]; then
        echo "import: $name has no script; skipping (not a verified capture)"
        continue
    fi
    if ! "$BIN" verify-input --script "$script" --oracle "$raw"; then
        echo "import: $name did not consume its script; not imported" >&2
        exit 1
    fi

    # Windows keeps a handle on a file that was just read; rewrite in place.
    rm -f "$ROOT/traces/reference/$name.csv"
    "$BIN" import --oracle "$raw" --out "$ROOT/traces/reference/$name.csv"
done
