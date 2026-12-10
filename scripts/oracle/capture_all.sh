#!/usr/bin/env bash
# Capture one or more oracle traces.
#
# Run on Windows (Git Bash); the capture itself runs inside WSL:
#   bash scripts/oracle/capture_all.sh jump wall crouch
#
# 1. Expand each scenario into `traces/scripts/<name>.oracle.csv` with the
#    Rust tool (the same expansion the Rust runner uses).
# 2. Build the instrumented game library and engine inside WSL.
# 3. Capture one `traces/raw/<name>.oracle.csv` per scenario.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DISTRO="${WSL_DISTRO:-archlinux}"

# Git Bash reports /c/Users/..., cmd reports C:/Users/...; WSL needs /mnt/c/....
to_wsl() {
    case "$1" in
        /mnt/*) printf '%s' "$1" ;;
        [A-Za-z]:*) printf '%s' "$1" | sed -e 's|^\([A-Za-z]\):|/mnt/\L\1|' ;;
        *) printf '%s' "$1" | sed -e 's|^/\([A-Za-z]\)/|/mnt/\L\1/|' ;;
    esac
}
WSL_ROOT="$(to_wsl "$ROOT")"

names=("$@")
if [ "${#names[@]}" -eq 0 ]; then
    names=(stand_still walk_forward jump land wall strafe walk_backward bhop crouch)
fi

cargo build -p hl-physics --bin hl-pmtrace >/dev/null

for name in "${names[@]}"; do
    ./target/debug/hl-pmtrace script \
        --scenario "parity/escenarios/$name.scn" \
        --out "traces/scripts/$name.oracle.csv" >/dev/null
done

wsl.exe -d "$DISTRO" -- bash -lc \
    "bash '$WSL_ROOT/scripts/oracle/capture_batch.sh' ${names[*]}"
