# parity/

Parity harness: runs the same input scenarios on the oracle (the Steam
Half-Life 1.1.2.2 build, or the MSVC x86 build of Xash3D + hlsdk) and on the
Rust build, then compares them tick by tick.

- `run_parity.sh`: runs `parity/escenarios/*.scn` with the Rust build and
  diffs each result against `traces/reference/<scenario>.csv`.
- `escenarios/`: deterministic input scenarios (text, one line per key).
- `configs/`: clean, deterministic configuration (ADR-008).

Format: [`traces/FORMAT.md`](../traces/FORMAT.md), v1. Tolerance: 0.01 unit
(`PARITY_TOL` overrides it).

## Running

```bash
HL_ASSETS_DIR=/path/to/half-life ./parity/run_parity.sh
```

The script prints one status per scenario and exits 1 if anything is not a
match:

| Status | Meaning |
|---|---|
| `passed` | reference and Rust traces agree |
| `failed` | they differ (or the Rust run produced nothing) |
| `blocked` | the reference trace does not exist yet |
| `skipped` | the map is missing from the assets |

`blocked` and `skipped` are reported, never counted as green.

## Capturing a scenario in Rust

```bash
cargo run -p hl-physics --bin hl-pmtrace -- run \
  --assets "$HL_ASSETS_DIR" --scenario parity/escenarios/jump.scn \
  --out traces/goldrust/jump.csv
```

The tool reads only the scenario and the BSP: fixed `msec`, fixed origin,
zero velocity, no config files.

## Capturing a scenario on the oracle

The reference trace comes from the original movement code, not from the Rust
build. `patches/0001-oracle-pmove-trace.patch` adds a runtime-opt-in hook at
the end of `PM_Move` in `pm_shared.c`; the build is a **copy** of
hlsdk-portable, never `vendor/` itself.

```bash
# inside WSL, where the Linux reference engine lives
bash scripts/oracle/capture_all.sh stand_still walk_forward jump
bash scripts/oracle/import_all.sh          # raw -> traces/reference/*.csv
```

What the pipeline does:

1. copies `vendor/hlsdk-portable` to `/tmp/gr-oracle-hlsdk` and applies the
   hook (`scripts/oracle/patch_pm_shared.py`);
2. builds `hl_amd64.so` and swaps it into `assets/valve/dlls/` for the run,
   restoring the previous library on exit;
3. starts the client under Xvfb on `c1a0` with `+host_framerate 0.05`, so the
   server ticks at 50 ms, drives one input pattern, and quits;
4. the hook writes `traces/raw/<name>.oracle.csv`: the start state, the
   movevars, and per tick the **server's** usercmd and the post-move state;
5. `hl-pmtrace import` writes `traces/reference/<name>.csv` (v1), and
   `hl-pmtrace replay` feeds the same usercmds to the Rust step.

The hook is off unless `GOLDRUST_ORACLE_PATH` is set, so the same build plays
normally. Client prediction rows are ignored (`pmove->server` filter), so the
trace is server-authoritative and is not recorded twice.

Input timing is wall-clock; that is harmless, because the recorded usercmd
stream is replayed exactly. `host_framerate 0.05` gives 50 ms ticks (the server
chops commands longer than 50 ms).

## Scenarios

| Scenario | Covers |
|---|---|
| `stand_still` | friction and ground state with no input |
| `walk_forward` | ground acceleration, wall stop, mid-run jump |
| `walk_backward` | backwards acceleration |
| `strafe` | sideways acceleration, both directions |
| `jump` | jump impulse and landing |
| `land` | falling, gravity, landing |
| `wall` | collision against the world |
| `bhop` | bunny hop with a jump on every landing |
| `crouch` | duck hull, duck timer, standing up |

When `traces/raw/<scenario>.oracle.csv` exists, the harness replays that
oracle's usercmds instead of the scenario file, so both traces see the same
commands. The scenario file is used only for scenarios without a capture yet.
