#!/usr/bin/env bash
# Parity suite: runs every scenario in `parity/escenarios/` on the Rust build
# and diffs it against the reference trace in `traces/reference/`.
#
# Format: `traces/FORMAT.md` (v1).
#
# Status of each step is printed as one of:
#   passed  - both traces exist and every field is inside tolerance
#   failed  - the traces differ
#   blocked - the reference trace does not exist yet (no oracle capture)
#   skipped - the map or the assets are missing
#
# `blocked` is not "green": the script exits 1 when any scenario is blocked or
# failed, so `just check` cannot pass without a real comparison.

set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2

BIN="${BIN:-target/debug/hl-pmtrace}"
TOL="${PARITY_TOL:-0.01}"
ASSETS="${HL_ASSETS_DIR:-$ROOT/assets}"

if [ ! -d "$ASSETS/valve/maps" ]; then
  echo "parity: assets not found in $ASSETS (set HL_ASSETS_DIR)" >&2
  echo "parity: every scenario is skipped, which is NOT a parity result" >&2
  exit 1
fi

if ! cargo build -p hl-physics --bin hl-pmtrace >/dev/null 2>&1; then
  echo "parity: cannot build $BIN" >&2
  exit 1
fi

mkdir -p traces/reference traces/goldrust

passed=0
failed=0
blocked=0
skipped=0
failed_names=()

for scenario in parity/escenarios/*.scn; do
  name="$(basename "$scenario" .scn)"
  actual="traces/goldrust/$name.csv"
  reference="traces/reference/$name.csv"
  map="$(sed -n 's/^map[[:space:]]\+//p' "$scenario" | head -1)"

  if [ ! -f "$ASSETS/valve/maps/$map.bsp" ]; then
    echo "skipped  $name (no $map.bsp)"
    skipped=$((skipped + 1))
    continue
  fi

  # An oracle capture records the exact usercmd stream; replay that instead of
  # the scenario's synthetic input so both traces see the same commands.
  raw="traces/raw/$name.oracle.csv"
  rm -f "$actual"
  if [ -f "$raw" ]; then
    if ! "$BIN" replay --assets "$ASSETS" --oracle "$raw" --out "$actual" >/dev/null; then
      echo "failed   $name (the Rust replay did not produce a trace)"
      failed=$((failed + 1))
      failed_names+=("$name")
      continue
    fi
  elif ! "$BIN" run --assets "$ASSETS" --scenario "$scenario" --out "$actual" >/dev/null; then
    echo "failed   $name (the Rust run did not produce a trace)"
    failed=$((failed + 1))
    failed_names+=("$name")
    continue
  fi

  if [ ! -f "$reference" ]; then
    if [ -f "$raw" ]; then
      echo "blocked  $name (raw capture exists; run scripts/oracle/import_all.sh)"
    else
      echo "blocked  $name (no reference trace in traces/reference/)"
    fi
    blocked=$((blocked + 1))
    continue
  fi

  if "$BIN" compare --reference "$reference" --actual "$actual" --tol "$TOL"; then
    echo "passed   $name"
    passed=$((passed + 1))
  else
    echo "failed   $name (outside tolerance $TOL)"
    failed=$((failed + 1))
    failed_names+=("$name")
  fi
done

echo "parity: $passed passed, $failed failed, $blocked blocked, $skipped skipped"

if [ "$failed" -gt 0 ]; then
  echo "parity: diverging scenarios: ${failed_names[*]}" >&2
  exit 1
fi
if [ "$blocked" -gt 0 ]; then
  echo "parity: $blocked scenario(s) have no oracle trace; this is not parity" >&2
  echo "parity: capture them with the reference build (see parity/README.md)" >&2
  exit 1
fi
if [ "$skipped" -gt 0 ]; then
  echo "parity: $skipped scenario(s) were skipped; this is not parity" >&2
  exit 1
fi

echo "parity: every scenario matches the oracle"
