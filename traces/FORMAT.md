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

- Lines starting with `#` are metadata: `key=value`, no spaces around `=`.
- The metadata block ends at the header line. Required keys: `hl-pmtrace`,
  `map`, `scenario`, `msec`, `source` (`reference` or `goldrust`).
- One line per simulation tick. `tick` starts at 0 and increases by 1.
- Floats are written with `{:.6}`. Integers are decimal. `checksum` is
  `0x` plus eight lowercase hex digits.
- An empty field is allowed only for `touched`.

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
| `touched` | sorted entity indices touched this tick, `;` separated | exact |
| `checksum` | FNV-1a over the origin and velocity `f32` bits | exact |

Integer and flag fields must match exactly. Floats use one tolerance for the
whole file; the default 0.01 unit is smaller than one Hammer unit and is the
tolerance proposed for review. A test may pass a different `--tol` only when
the trace metadata records why.

A divergence is a **bug**, a **mechanic** (intended, documented) or
**unknown**. Unknown divergences are never accepted silently.

## Determinism rules

- Inputs are a scenario file and a fixed `msec`; never wall-clock time.
- The simulation starts at a fixed origin and zero velocity, and the scenario
  states the map. No save game, `config.cfg` or `skill.cfg` is read.
- The oracle must run with a versioned clean config (ADR-008).
- One thread, one step order, no randomness in the recorded fields.

## What a trace does not prove

A trace compares physics state only. It does not cover rendering, audio,
triggers, AI or network prediction. Those need their own scenarios when the
matching subsystem exists.
