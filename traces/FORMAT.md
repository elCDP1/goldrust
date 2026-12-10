# Trace format, v1

A trace is one deterministic player simulation recorded tick by tick. The
oracle (Half-Life 1.1.2.2, or the MSVC x86 build of Xash3D + hlsdk) and the
Rust implementation write the same format, so a plain diff finds a divergence.

`traces/FORMAT.md` is the single source of truth. `parity/run_parity.sh`
implements it. This is the format required by ADR-006 (versionable CSV,
`*.csv` and `*.json` in Git); the per-file metadata header is additive and
does not change the decision. It is proposed as **ADR-011** for review.

## Files

| Path | Contents | In Git |
|---|---|---|
| `traces/reference/<scenario>.csv` | oracle capture | yes |
| `traces/goldrust/<scenario>.csv` | Rust capture | yes |
| `traces/demos/`, `traces/raw/` | demos and raw dumps | no |

File name = scenario name in `parity/escenarios/<scenario>.scn`.

## Structure

```text
# hl-pmtrace v1
# map=c1a0
# scenario=walk_forward
# msec=100
# source=goldrust
tick,ox,oy,oz,vx,vy,vz,px,py,pz,buttons,onground,waterlevel,ducking,movetype,onladder,touched,checksum
0,484,318,-204,0,0,0,0,0,0,0,0,0,0,3,0,,0x8f2a13c4
1,484,318,-204,28.84,0,0,0,0,0,8,0,0,0,3,0,0,0x11ac05d2
```

- The first line is `# hl-pmtrace v1`. The other metadata lines are
  `key=value`, no spaces around `=`. Required keys: `map`, `scenario`, `msec`,
  `source` (`reference` or `goldrust`).
- The metadata block ends at the header line.
- One line per simulation tick. `tick` starts at 0 and increases by 1.
- Floats are written with `{:.6}`. Integers are decimal. `checksum` is
  `0x` plus eight lowercase hex digits.
- An empty field is allowed only for `touched`.
- `touched` carries the **model name** of each touched entity, the identity
  both sides have: `*N` for a brush submodel, `maps/<map>.bsp` for the world.
  The oracle reads `physents[ent].name`; the Rust replay turns its submodel
  index into the same string. Edict numbers depend on what the game library
  removes at spawn time and entity-lump indices depend on the BSP, so neither
  can be compared across the two sides. Captures older than 2026-12-10 record
  the edict number instead; the five scenarios that still use them touch
  nothing in their trace, so the column is empty on both sides.

## Columns

| Column | Meaning | Comparison |
|---|---|---|
| `tick` | simulation step | exact |
| `ox,oy,oz` | `pmove->origin` | `--tol` (default 0.01) |
| `vx,vy,vz` | `pmove->velocity` | `--tol` |
| `px,py,pz` | `pmove->angles` (pitch, yaw, roll) | `--tol` |
| `buttons` | `usercmd.buttons` after parameter checks | exact |
| `onground` | `pmove->onground` (`-1` = air) | exact |
| `waterlevel` | `0..3` | exact |
| `ducking` | `1` when `FL_DUCKING` is set | exact |
| `movetype` | `pmove->movetype` | exact |
| `onladder` | `1` when `PM_Ladder` found a ladder | exact |
| `touched` | model names of the entities touched this tick, `;` separated | exact (see below) |
| `checksum` | FNV-1a over the origin and velocity `f32` bits | informational |

Integer and flag fields must match exactly. Floats use one tolerance for the
whole file; the default 0.01 unit is smaller than one Hammer unit and is the
tolerance proposed for review. A test may pass a different `--tol` only when
the trace metadata records why.

The `checksum` is derived from the floats. The comparator counts ticks whose
checksum differs and prints `bitwise drift: N/M ticks...`, but a bit-level
difference does not fail the tolerance check: it shows drift below the printed
precision. A trace can pass within tolerance and still drift; both facts are
reported.

`msec` is the nominal tick length. Oracle captures use 50 ms because the
server splits longer commands. The per-tick `msec` and the command itself live
in the raw capture (`traces/raw/`, ignored by Git), and the v1 file cannot be
replayed without them. The Rust trace is produced by `hl-pmtrace replay` from
that raw capture, not from a synthetic scenario.

## Input script (`goldrust-script v1`)

The reference server takes its input from a script, one row per authoritative
move (see ADR-014). `hl-pmtrace script` writes it from a scenario, so the Rust
step and the reference run the same commands:

```text
# goldrust-script v1
# map=c1a0
# scenario=jump
# ticks=100
# spawn_z=0
msec,buttons,forward,side,up,autojump
50,0,0.0,0.0,0.0,0
50,2,320.0,0.0,0.0,0
```

- `buttons` uses the GoldSrc bits (`IN_JUMP` 2, `IN_DUCK` 4, `IN_USE` 32).
- `autojump` 1 asks the server to press `IN_JUMP` only while the player is on
  the ground, which is how bunny hop input follows the real server state.
- `spawn_z` offsets the player up before the first move. No other spawn
  override exists; the map's `info_player_start` is the origin.
- `hl-pmtrace verify-input --script S --oracle RAW` proves that every row was
  consumed exactly once with the same `msec`, buttons and axes. A capture that
  fails the check is not imported.

The script is derived data: `traces/scripts/` is ignored by Git and
regenerated from `parity/escenarios/`.

A divergence is a **bug**, a **mechanic** (intended, documented) or
**unknown**. Unknown divergences are never accepted silently.

## Determinism rules

- Inputs are a scenario file and a fixed `msec`; never wall-clock time. The
  reference consumes the expanded script, so a key binding, a slow frame or a
  missing key cannot change the input.
- The simulation starts at a fixed origin and zero velocity, and the scenario
  states the map. No save game, `config.cfg` or `skill.cfg` is read.
- The oracle must run with a versioned clean config (ADR-008).
- One thread, one step order, no randomness in the recorded fields.

## What a trace does not prove

A trace compares physics state only. It does not cover rendering, audio,
triggers, AI or network prediction. Those need their own scenarios when the
matching subsystem exists.
