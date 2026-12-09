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

The reference trace must come from the original engine, not from the Rust
build:

1. Start the original game on `c1a0` (`map c1a0` in the console).
2. Load the clean config from `configs/` so no `autoexec.cfg`, skill or
   sensitivity setting changes the movement.
3. Apply the same `msec`, origin and button sequence as the scenario.
4. Write the fields of `traces/FORMAT.md` for each tick into
   `traces/reference/<scenario>.csv`.

The capture tool for step 3–4 is the remaining blocker: the MSVC x86 build of
Xash3D and the hlsdk trace hook do not exist yet (see `WORKSPACE.md` §8). Until
then every scenario is `blocked`, and this harness says so instead of passing.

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
