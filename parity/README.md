# parity/

Parity harness: runs the same input scenarios on the oracle (the Steam
Half-Life 1.1.2.2 build, or the MSVC x86 build of Xash3D + hlsdk) and on the
Rust build, then compares them tick by tick.

- `run_parity.sh`: runs `parity/escenarios/*.scn` with the Rust build and
  diffs each result against `traces/reference/<scenario>.csv`.
- `escenarios/`: deterministic input scenarios (text, one line per key).
- `configs/oracle.cfg`: clean, deterministic configuration for oracle captures
  (ADR-008).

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
build. Two opt-in patches (see `patches/`) are applied to a **copy** of
hlsdk-portable, never to `vendor/` itself:

- `0001` records the server-side `PM_Move` (the usercmd it consumed and the
  state it produced);
- `0002` feeds it scripted usercmds, one per authoritative tick, so no
  keyboard or mouse has to be simulated.

```bash
# Linux or WSL, with the user's assets and the reference engine built
bash scripts/oracle/build_linux.sh                 # patched hl_amd64.so
bash scripts/oracle/capture_all.sh stand_still jump bhop
bash scripts/oracle/import_all.sh                  # raw -> traces/reference/*.csv
```

What a capture does:

1. expands `parity/escenarios/<name>.scn` into a command script with
   `hl-pmtrace script` (50 ms commands; a 100 ms scenario tick becomes two);
2. stages an isolated game directory (`scripts/oracle/stage_game_dir.sh`): a
   symlink copy of `valve/` with the clean `parity/configs/oracle.cfg`, no
   autoexec or saves, and the patched library. The original installation is not
   written;
3. starts the engine under Xvfb with `+host_framerate 0.05` and
   `GOLDRUST_ORACLE_SCRIPT` / `GOLDRUST_ORACLE_PATH` set;
4. the patched library rewrites each server-side usercmd in `CmdStart()`, the
   trace hook records the command `PM_Move` consumed and the resulting state,
   and after the last command the library asks the engine to quit;
5. `hl-pmtrace verify-input` checks that the recorded commands are exactly the
   scripted ones. A capture that fails this check is discarded;
6. `hl-pmtrace import` writes `traces/reference/<name>.csv` (v1), and
   `hl-pmtrace replay` feeds the same commands to the Rust step.

Both hooks are inert unless their environment variable is set, so the same
library plays normally. Client prediction never goes through `CmdStart` and is
filtered out of the trace (`server` flag), so the trace is server-authoritative.

### Checking the pipeline without game data

```bash
bash scripts/oracle/selftest.sh
```

Builds the original `pm_shared.c` with both hooks against a stub flat world
(AddressSanitizer and UBSan enabled) and checks that all scenarios reach
`PM_Move` unchanged, that a scripted jump produces a jump button, a ground
transition and vertical velocity on the right tick, that the bunny hop re-jumps
after each landing, and that the injection is off by default and fails loudly
on a bad script. This validates the plumbing; it says nothing about parity on a
real map.

### Command scripts

`hl-pmtrace script --scenario FILE --out FILE [--msec 50]` writes a
`goldrust-script v1` file: metadata (`map`, `origin` or `origin_dz`) and one row
per command (`tick,msec,buttons,forward,side,up,pitch,yaw,roll,autojump`).
`autojump=1` adds `IN_JUMP` while the player is on the ground, which is how the
closed-loop `bhop` scenario is expressed. The server splits commands longer than
50 ms, so scripts reject larger values.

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
Phase semantics: a later `input` line replaces an earlier one as a whole for the
ticks it covers (it does not merge), so in `walk_forward` the forward request is
dropped during the jump phase.
