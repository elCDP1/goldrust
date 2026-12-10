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
# on Windows (Git Bash); the capture runs inside WSL
bash scripts/oracle/capture_all.sh stand_still walk_forward jump
bash scripts/oracle/import_all.sh          # verify, then raw -> traces/reference/
```

What the pipeline does:

1. `hl-pmtrace script` expands the scenario into
   `traces/scripts/<name>.oracle.csv` with the same code that runs the Rust
   step (see `traces/FORMAT.md`, `goldrust-script v1`);
2. copies `vendor/hlsdk-portable` to `/tmp/gr-oracle-hlsdk` and applies the
   trace hook (`scripts/oracle/patch_pm_shared.py`);
3. copies `vendor/xash3d-fwgs` to `/tmp/gr-oracle-engine-tree`, applies the
   usercmd injector (`scripts/oracle/patch_sv_pmove.py`) and installs the
   engine into `build/oracle/xash3d-inject`;
4. builds `hl_amd64.so` and swaps it into `assets/valve/dlls/` for the run,
   restoring the previous library on exit;
5. starts the engine under Xvfb on `c1a0` with `+host_framerate 0.05`, so the
   server ticks at 50 ms; `SV_RunCmd` takes one script row per authoritative
   move, and the run ends by itself after the last row;
6. the hook writes `traces/raw/<name>.oracle.csv`: the start state, the
   movevars, and per tick the **server's** usercmd and the post-move state;
7. `hl-pmtrace verify-input` proves every row was consumed once, then
   `hl-pmtrace import` writes `traces/reference/<name>.csv` (v1), and
   `hl-pmtrace replay` feeds the same usercmds to the Rust step.

Both hooks are off unless their environment variable is set
(`GOLDRUST_ORACLE_PATH`, `GOLDRUST_ORACLE_SCRIPT`), so the same builds play
normally. Client prediction rows are ignored (`pmove->server` filter), so the
trace is server-authoritative and is not recorded twice.

The input is the script, not a key press: no window focus, key binding or
frame timing can change it. `host_framerate 0.05` gives 50 ms ticks (the server
chops commands longer than 50 ms), and the injector writes `msec` itself.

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

## Known divergence on c1a0

`walk_forward`, `wall`, `walk_backward` and `bhop` diverge on the first brush
entity the player meets (tick 8 for the forward runs, tick 26 backwards). The
reference pushes the player (a moving `func_door` brush in the spawn corridor);
the Rust collision world contains only the world model, so the player walks
through. That is a real gap, not a tolerance problem: brush-model collision and
moving entities are not modelled yet.
