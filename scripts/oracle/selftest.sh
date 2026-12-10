#!/usr/bin/env bash
# Self-test of the oracle command injection, no game assets needed.
#
#   bash scripts/oracle/selftest.sh
#
# Builds the ORIGINAL pm_shared.c (vendor/hlsdk-portable, patched in a temporary
# copy) together with a stub-world harness, feeds it scripted commands from the
# parity scenarios and checks that:
#
#   1. the scripted commands reach the authoritative PM_Move unchanged
#      (`hl-pmtrace verify-input`);
#   2. a scripted jump shows up as a nonzero jump button, a vertical velocity
#      and a position change on the right tick;
#   3. the injection is off by default and fails loudly on a bad script.
#
# It proves the plumbing. It does not prove parity with a real map: that needs
# scripts/oracle/capture_scripted.sh on the user's assets.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="${HLSDK_DIR:-$ROOT/vendor/hlsdk-portable}"
WORK="${SELFTEST_DIR:-$(mktemp -d /tmp/gr-selftest.XXXXXX)}"
CC="${CC:-gcc}"

[ -f "$SRC/pm_shared/pm_shared.c" ] || {
    echo "selftest: $SRC has no pm_shared/pm_shared.c (run scripts/fetch-vendor.sh)" >&2
    exit 2
}

echo "selftest: working in $WORK"
rm -rf "$WORK"; mkdir -p "$WORK/tree"
(cd "$SRC" && tar cf - --exclude=.git --exclude=build --exclude=freevgui --exclude=android --exclude=cl_dll .) \
    | (cd "$WORK/tree" && tar xf -)

python3 "$ROOT/scripts/oracle/patch_pm_shared.py" "$WORK/tree/pm_shared/pm_shared.c" >/dev/null
python3 "$ROOT/scripts/oracle/patch_cmdstart.py" "$WORK/tree" >/dev/null

# The harness and the real game library include the same goldrust_inject.h.
cmp -s "$ROOT/scripts/oracle/goldrust_inject.h" "$WORK/tree/dlls/goldrust_inject.h"

(
    cd "$WORK/tree"
    "$CC" -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        -Wall -Wno-unused-function -Dstricmp=strcasecmp -Dstrnicmp=strncasecmp \
        -I common -I engine -I pm_shared -I public -I dlls \
        "$ROOT/scripts/oracle/selftest/inject_harness.c" \
        pm_shared/pm_shared.c pm_shared/pm_math.c -lm -o "$WORK/harness"
)

cargo build -q --manifest-path "$ROOT/Cargo.toml" -p hl-physics --bin hl-pmtrace
PMTRACE="$ROOT/target/debug/hl-pmtrace"

run() { # run <scenario> -> $WORK/<scenario>.script.csv, $WORK/<scenario>.trace.csv
    local name="$1"
    "$PMTRACE" script --scenario "$ROOT/parity/escenarios/$name.scn" --out "$WORK/$name.script.csv" >/dev/null
    rm -f "$WORK/$name.trace.csv" "$WORK/$name.script.csv.done"
    GOLDRUST_ORACLE_SCRIPT="$WORK/$name.script.csv" \
    GOLDRUST_ORACLE_PATH="$WORK/$name.trace.csv" \
    GOLDRUST_ORACLE_MAP=flat "$WORK/harness" 2>"$WORK/$name.log"
    "$PMTRACE" verify-input --script "$WORK/$name.script.csv" --oracle "$WORK/$name.trace.csv"
    grep -q '^commands=' "$WORK/$name.script.csv.done"
}

echo "== 1. every scenario reaches PM_Move unchanged"
for scenario in stand_still walk_forward walk_backward strafe jump land wall bhop crouch; do
    printf '   %-14s ' "$scenario"
    run "$scenario"
done

echo "== 2. the scripted jump changes the state on the scripted tick"
python3 - "$WORK/jump.trace.csv" <<'PY'
import csv, sys
rows = [r for r in csv.reader(l for l in open(sys.argv[1]) if not l.startswith('#'))]
head, rows = rows[0], rows[1:]
col = {n: i for i, n in enumerate(head)}
get = lambda t, n: float(rows[t][col[n]])
JUMP_TICKS = (10, 11)              # scenario tick 5 of 100 ms, as two 50 ms ticks
assert all(int(get(t, 'buttons')) & 2 for t in JUMP_TICKS), "IN_JUMP missing"
assert int(get(9, 'buttons')) == 0 and int(get(12, 'buttons')) == 0, "jump leaked"
assert get(9, 'onground') == 0 and get(10, 'onground') == -1, "no ground transition"
assert get(9, 'oz') == 36.0 and get(10, 'oz') > 36.0, "no position change"
assert get(10, 'vz') > 200.0, "no upward velocity"
assert get(80, 'onground') == 0 and abs(get(159, 'oz') - 36.0) < 1e-3, "did not land"
print(f"   tick 10: buttons=2 onground=-1 vz={get(10,'vz'):.3f} oz={get(10,'oz'):.3f}")
PY

echo "== 3. bunny hop presses jump again after every landing"
python3 - "$WORK/bhop.trace.csv" <<'PY'
import csv, sys
rows = [r for r in csv.reader(l for l in open(sys.argv[1]) if not l.startswith('#'))]
head, rows = rows[0], rows[1:]
col = {n: i for i, n in enumerate(head)}
jumps = [int(r[col['tick']]) for r in rows if int(r[col['buttons']]) & 2]
assert len(jumps) >= 6, f"expected repeated jumps, saw {jumps}"
print(f"   {len(jumps)} jump ticks, first {jumps[:6]}")
PY

echo "== 4. spawn offset (land scenario starts 64 units up)"
python3 - "$WORK/land.trace.csv" <<'PY'
import csv, sys
rows = [r for r in csv.reader(l for l in open(sys.argv[1]) if not l.startswith('#'))]
head, rows = rows[0], rows[1:]
col = {n: i for i, n in enumerate(head)}
first, last = float(rows[0][col['oz']]), float(rows[-1][col['oz']])
assert first > 90.0, f"origin_dz was not applied (z={first})"
assert abs(last - 36.0) < 1e-3, f"did not land (z={last})"
print(f"   starts at z={first:.3f}, lands at z={last:.3f}")
PY

echo "== 5. off by default, loud on a bad script"
rm -f "$WORK/off.trace.csv"
env -u GOLDRUST_ORACLE_SCRIPT -u GOLDRUST_ORACLE_PATH "$WORK/harness" 2>"$WORK/off.log"
grep -q "ran 1 ticks" "$WORK/off.log"
[ ! -e "$WORK/off.trace.csv" ]
echo "   no variables: one plain tick, no files written"

printf '# goldrust-script v1\n# map=c1a0\ntick,msec,buttons,forward,side,up,pitch,yaw,roll,autojump\n0,100,0,0,0,0,0,0,0,0\n' > "$WORK/bad.csv"
set +e
GOLDRUST_ORACLE_SCRIPT="$WORK/bad.csv" "$WORK/harness" 2>"$WORK/bad.log"
status=$?
set -e
[ "$status" -eq 2 ] && grep -q "msec must be in 1..50" "$WORK/bad.log"
echo "   msec 100 in a script: exit 2 ($(tail -1 "$WORK/bad.log" | cut -c1-70)...)"

echo "selftest: OK"
