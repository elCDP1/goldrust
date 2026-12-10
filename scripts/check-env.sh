#!/usr/bin/env bash
# Checks the project environment and prints OK/MISSING for each item.
#
# Usage:
#   bash scripts/check-env.sh
#
# Returns 0 when every required item is present, 1 otherwise.
# Assets are located through HL_ASSETS_DIR or the `assets_dir` key in
# config.local.toml (both outside Git).

set -u

ok=0
fail=0
warn=0

green()  { printf '\033[32m%s\033[0m' "$1"; }
red()    { printf '\033[31m%s\033[0m' "$1"; }
yellow() { printf '\033[33m%s\033[0m' "$1"; }

# $1 = command, $2 = yes/optional
check_cmd() {
    local name="$1" required="$2" path
    if path="$(command -v "$name" 2>/dev/null)"; then
        printf '[%s] %-18s %s\n' "$(green OK)" "$name" "$path"
        ok=$((ok + 1))
    else
        if [ "$required" = "yes" ]; then
            printf '[%s] %-18s %s\n' "$(red MISSING)" "$name" "required"
            fail=$((fail + 1))
        else
            printf '[%s] %-18s %s\n' "$(yellow MISSING)" "$name" "recommended (not blocking)"
            warn=$((warn + 1))
        fi
    fi
}

echo "== System =="
uname -a 2>/dev/null || echo "uname not available"
echo

echo "== Toolchain and tools =="
check_cmd rustc   yes
check_cmd cargo   yes
check_cmd git     yes
check_cmd rustup  optional
check_cmd just    optional
check_cmd python3 optional
check_cmd node    optional
check_cmd java    optional
check_cmd cmake   optional
check_cmd ninja   optional
echo

if command -v rustc >/dev/null 2>&1; then
    echo "rustc:  $(rustc --version)"
fi
if command -v cargo >/dev/null 2>&1; then
    echo "cargo:  $(cargo --version)"
fi
if command -v rustup >/dev/null 2>&1; then
    echo "host:   $(rustup show active-toolchain 2>/dev/null || echo 'unknown')"
fi
echo

echo "== Assets (local copy owned by the user) =="
assets_dir="${HL_ASSETS_DIR:-}"

if [ -z "$assets_dir" ] && [ -f config.local.toml ]; then
    assets_dir="$(sed -n 's/^[[:space:]]*assets_dir[[:space:]]*=[[:space:]]*"\(.*\)".*/\1/p' config.local.toml | head -n 1)"
fi

if [ -z "$assets_dir" ]; then
    printf '[%s] %s\n' "$(red MISSING)" "HL_ASSETS_DIR / config.local.toml not set"
    fail=$((fail + 1))
else
    # Translate Windows paths (C:/...) to the WSL form so they can be checked.
    probe="$assets_dir"
    case "$probe" in
        [A-Za-z]:/*)
            drive="$(printf '%s' "$probe" | cut -c1 | tr 'A-Z' 'a-z')"
            rest="$(printf '%s' "$probe" | cut -c3-)"
            probe="/mnt/$drive$rest"
            ;;
    esac
    if [ -d "$probe/valve" ]; then
        printf '[%s] %-18s %s\n' "$(green OK)" "assets" "$assets_dir (valve/ present)"
        ok=$((ok + 1))
    else
        printf '[%s] %-18s %s\n' "$(red MISSING)" "assets" "$assets_dir (missing valve/)"
        fail=$((fail + 1))
    fi
fi
echo

echo "Summary: $ok OK, $fail required missing, $warn recommended missing"
if [ "$fail" -ne 0 ]; then
    echo "See docs/fase1.md for what to install."
    exit 1
fi
if [ "$warn" -ne 0 ]; then
    echo "Minimum environment ready; install the recommended tools you need."
else
    echo "Environment ready."
fi
