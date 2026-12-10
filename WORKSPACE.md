# WORKSPACE.md — technical context for goldrust

> Primary context document for every development session. Read this before you
> inspect the repository. Rules live in [`AGENTS.md`](AGENTS.md); procedure and
> commands live in [`WORKFLOW.md`](WORKFLOW.md).
>
> Last review: 2026-12-09, H5 extended session. All claims below were checked
> against the working tree on branch `main` (parent `02a9935`, then the H5
> commits). Re-check the Git log before trusting a status row.

---

## 1. Status at a glance

| Area | State |
|---|---|
| Rust workspace | Builds; 9 crates; 129 tests pass with the local assets (83 in `hl-physics`) |
| Assets parsers | BSP v30, WAD3, PAK, SPR v1/v2, WAV, MDL studio v10: implemented and tested |
| Missing parsers | DEM |
| Player physics | Full player step: hull collision from real BSPs, `PM_FlyMove`, `PM_WalkMove`, water, ladders, duck state, entity and brush-model traces, touch list; not yet compared with the oracle |
| Engine (`hl-engine`) | Empty crate |
| Game (`hl-game`) | Empty crate |
| Renderer (`hl-render`) | Empty crate |
| Parity harness | Works end to end: scripted oracle capture, input verification, replay, comparator. On `c1a0`: 5 passed, 4 failed, 0 blocked |
| Oracle build (MSVC x86) | `hl.dll`, `client.dll`, `xash3d.exe`, `xash.dll` and `xash_ded.dll` build with MSVC x86 and are PE32 i386; no per-tick capture hook yet |
| Playable reference build | Xash3D FWGS + hlsdk-portable on Linux x86_64 (Phase 1) |
| CI | None configured |

The Rust code is **not** in the runtime path yet. The only playable system is
the C/C++ reference build described in [`docs/fase1.md`](docs/fase1.md). Do not
describe goldrust as a working Rust game.

---

## 2. Mission and final objective

Replace both major parts of Half-Life with native Rust:

1. **Xash3D FWGS (engine).** Host loop and lifecycle, filesystem and resource
   loading, console and cvars, input, sound, networking, physics glue,
   renderer, and the engine functions exposed to game code.
2. **Half-Life game code.** Server rules and entities, client HUD and input,
   weapons, NPC AI, triggers, player movement and save/load.

The end state is one native binary (`hl-bin`) that runs the user's own game
assets with no C/C++ engine and no C/C++ game library. During the migration, an
FFI bridge (`hl-ffi`) may load the C game library while the Rust engine grows.

Correctness is behavioural: the original game is the oracle. Performance work
comes last and never changes observable output.

---

## 3. Current architecture

### 3.1 Two layers today

```text
┌──────────────────────────────────────────────────────────────┐
│ Reference system (C/C++, exists and runs)                    │
│  Xash3D FWGS engine (vendor/xash3d-fwgs)                     │
│  hlsdk-portable game library (vendor/hlsdk-portable)         │
│  Loads the user's assets from assets/valve/                  │
└──────────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────────┐
│ Rust workspace (compiles, mostly not wired together)         │
│  hl-formats  hl-math  hl-physics   (implemented)             │
│  hl-engine   hl-game  hl-render    (empty)                   │
│  hl-net      hl-ffi   hl-bin       (empty/stub)              │
└──────────────────────────────────────────────────────────────┘
```

There is no link yet between the two layers. No Rust code loads a map, runs a
tick or draws a frame.

### 3.2 Intended boundaries

- **Engine owns the platform**: window, input devices, clock, filesystem,
  sound device, network sockets, OpenGL context, console, cvars.
- **Game owns the rules**: entities, weapons, damage, AI, triggers, game mode,
  save data. It talks to the engine only through an explicit interface.
- **Shared data**: formats (`hl-formats`), vector maths and movement
  (`hl-math`, `hl-physics`). These crates must not depend on the engine.
- **No global mutable state across modules.** The C engine uses globals
  heavily; the Rust port passes an explicit context or uses a context owned by
  the host loop.
- **One owner per interface.** A subsystem is either C or Rust at a given
  time, never both writing the same state.

### 3.3 Interface to reproduce

GoldSrc game libraries use the public SDK interface, not a stable OS ABI. The
relevant pieces are:

- server: `enginefuncs_t`, `globalvars_t`, `GetEntityAPI`/`GetEntityAPI2`,
  `GiveFnptrsToDll`, `DLIGHTS`/`NEW_DLL_FUNCTIONS`;
- client: `cl_enginefunc_t`, `ClientFnptrs`, `Initialize`, `HUD_Init`,
  `HUD_VidInit`, `HUD_Redraw`;
- engine-side extension tables used by Xash3D FWGS (`physics API`,
  `HUD_GetRenderInterface`, and similar optional exports).

Read the exact structures in `vendor/hlsdk-portable/dlls/dllapi.h`,
`vendor/hlsdk-portable/cl_dll/cdll_int.h` and the matching headers in
`vendor/xash3d-fwgs/engine/` before defining a Rust ABI. Do not guess field
order: add `size_of`/`offset_of` tests against the C headers.

---

## 4. Repository map

```text
goldrust/
├── AGENTS.md              permanent rules (English)
├── WORKSPACE.md           this file: context and state
├── WORKFLOW.md            process, branches, gates
├── LICENSES.md            component licences and open legal questions
├── README.md              short entry point
├── Cargo.toml             Rust workspace root (edition 2024, resolver 3)
├── rust-toolchain.toml    stable toolchain + clippy/rustfmt/llvm-tools
├── deny.toml              cargo-deny policy (licences, sources, bans)
├── justfile               project commands
├── .githooks/             pre-commit and pre-push safety checks
├── crates/
│   ├── hl-formats/        GoldSrc binary formats
│   ├── hl-math/           vector, angle and matrix maths
│   ├── hl-physics/        player movement and trace abstraction
│   ├── hl-engine/         engine subsystems (empty)
│   ├── hl-game/           game rules and entities (empty)
│   ├── hl-render/         renderer (empty)
│   ├── hl-net/            networking (empty)
│   ├── hl-ffi/            temporary C bridge (empty)
│   └── hl-bin/            final binary (stub that exits with code 1)
├── vendor/                third-party reference repos (submodules)
├── patches/               project patches over vendor/ (empty)
├── parity/                parity harness (not implemented)
├── traces/                reference traces and format (no format yet)
├── scripts/               environment, build, smoke and asset scripts
├── benches/               criterion benchmarks (none yet)
├── fuzz/                  cargo-fuzz targets (none yet)
├── docs/                  decisions, phase reports, progress, vendor pins
├── assets/                user's Valve copy (git-ignored)
├── analysis/              REA/Ghidra output (git-ignored)
├── build/                 C/C++ build artefacts (git-ignored)
├── rust/                  obsolete Phase 1 skeleton (README only)
└── target/                Cargo output (git-ignored)
```

There is no `.github/` directory and no CI pipeline. Quality checks run
locally through hooks and `just`.

---

## 5. Vendor repositories

All four are Git submodules with `ignore = all`. Never edit them in place.
Pinned commits are in [`docs/vendor-pins.md`](docs/vendor-pins.md), generated by
`scripts/fetch-vendor.sh`.

| Repo | Role | Licence |
|---|---|---|
| `vendor/xash3d-fwgs` | GoldSrc-compatible engine; main behavioural reference for the engine port | GPL-3.0 |
| `vendor/hlsdk-portable` | Portable Half-Life game and client code; reference for the game port | Valve HL SDK licence |
| `vendor/halflife` | Official Valve SDK; canonical game-code reference | Valve HL SDK licence |
| `vendor/rehlds` | Reconstructed GoldSrc server; useful for server bugs and protocol details | GPL-3.0 |

Useful starting points:

- engine structures and formats: `vendor/xash3d-fwgs/common/bspfile.h`,
  `common/wadfile.h`, `engine/sprite.h`, `engine/client/cl_sprite.c`;
- player movement: `vendor/hlsdk-portable/pm_shared/pm_shared.c` and the
  matching `pm_*` modules;
- game rules and entities: `vendor/hlsdk-portable/dlls/`;
- client HUD: `vendor/hlsdk-portable/cl_dll/`.

Never use GitHub ZIP archives for Xash3D: they omit submodules. Always clone
with `--recursive`.

---

## 6. Rust crates

| Crate | Responsibility | State |
|---|---|---|
| `hl-formats` | Parse BSP v30, WAD3, PAK, SPR, WAV, MDL; later DEM | BSP/WAD/PAK/SPR/WAV/MDL implemented and unit-tested; validated against local assets |
| `hl-math` | `Vec3`, angle vectors, matrices, angle helpers with GoldSrc `f32` semantics | Implemented; 14 tests |
| `hl-physics` | Complete player step over the `TraceWorld` trait: hulls, fly/walk/water/ladder movement, duck state, entity and brush-model collision, position categories, touch list | Implemented; 83 tests (75 unit, 8 real-map over 125 maps); not yet compared with the oracle |
| `hl-engine` | Host loop, VFS, console/cvars, input, sound, engine APIs | Empty |
| `hl-game` | Entities, weapons, NPCs, triggers, save/load | Empty |
| `hl-render` | GoldSrc-faithful renderer | Empty |
| `hl-net` | Networking and multiplayer | Empty |
| `hl-ffi` | Temporary bridge to C game library | Empty |
| `hl-bin` | Final `hl-rs` binary | Stub; exits with code 1 and a clear message |

### 6.1 `hl-formats` public surface

- `Bsp::parse`, `lump`, `lump_data`, `entities_bytes`, `entities`,
  `planes`, `vertices`, `nodes`, `leaves`, `clip_nodes`, `tex_info`, `faces`,
  `edges`, `surf_edges`, `mark_surfaces`, `models`, `textures`, `mip_pixels`.
- `Wad::parse`, `lumps`, `find`, `lump_data`, `palette`, `miptex`.
- `Pak::parse`, `entries`, `entry`, `read`.
- `Sprite::parse` with `SpriteFrame::Single` and `SpriteFrame::Group`.
- `Wav::parse`, `sample_frames`, `loop_points`.
- `Mdl::parse` with `header`, `bones`, `bone_controllers`, `hitboxes`,
  `sequences` (events and pivots), `sequence_groups`, `textures`,
  `texture_pixels`, `texture_palette`, `skin_refs`, `body_parts`,
  `attachments`; `SequenceGroupData::parse` for `model.NN.mdl` files.
- `Reader` with bounds-checked little-endian reads; `FormatError` for every
  failure. Parsers do not panic on malformed input.

### 6.2 `hl-physics` public surface

`MoveVars` (Half-Life defaults), `check_velocity`, `clip_velocity`, `friction`,
`accelerate`, `air_accelerate`, `add_gravity`, `add_correct_gravity`,
`fixup_gravity_velocity`, `prevent_mega_bunny_jumping`, `spline_fraction`,
`calc_roll`, `drop_punch_angle`, `add_to_touched`, `fly_move`, the
`TraceWorld` trait, and the `TraceResult`/`FlyMoveState` types.

`hl-physics::hull` ports `PM_HullPointContents` and
`PM_RecursiveHullCheck` over planes and clip nodes, plus the six-node
`PM_HullForBox` hull. `hl-physics::walk` ports `PM_WalkMove`: direct move,
plain slide, step-up slide and the distance comparison. `hl-physics::bsp`
(`BspModel::from_bsp_model`) builds hull 0 from the node lump and hulls 1 to 3
from clip nodes, plus `BspWorld` as a `TraceWorld`. `hl-physics::water` ports
`PM_InWater`, `PM_CheckWater` (water level, type and currents) and
`PM_WaterMove`.

The H5 package adds:

- `collision`: `CollisionWorld` with the world as entity 0, `PhysEntity` bounds
  (`PHYS_BOX`, `PHYS_BSP_BRUSH`), ignore entities, trace flags, rotated brush
  hulls, `PM_PlayerTrace`/`PM_TraceModel`/`PM_TestPlayerPosition` semantics.
- `ladder`: `PM_Ladder` detection and `PM_LadderMove` with trace, friction,
  jump-off and vertical/lateral movement.
- `duck`: `PM_Duck`, `PM_UnDuck`, `PM_FixPlayerCrouchStuck`,
  `PM_ReduceTimers`, the duck spline, hull switch and the ceiling test that
  blocks standing up.
- `position`: `PM_CatagorizePosition` (ground, water level, water type).
- `player_move`: the ordered `PM_PlayerMove` step (parameters, timers,
  category, ladder, duck, dispatch, gravity, water jump, jump, friction, air
  and walk move, re-categorize), plus `PM_CheckWaterJump` and `PM_WaterJump`.

Documented limits, not hidden: `PM_CheckStuck` and its 54-offset table are
reported, not simulated; studio hitboxes and `SOLID_CUSTOM` sweeps are absent;
sounds, decals and triggers belong to the engine and game layers. Collision
between the player and other moving entities is a single-best-hit trace, as in
`PM_PlayerTrace`; it is not a swept multi-body solver.

---

## 7. Build environments and verified commands

### 7.1 This machine

| Item | Value |
|---|---|
| Host OS | Windows 11 Pro x64 |
| Shell | Git Bash for agent commands; PowerShell 5.1 available |
| Linux build | WSL2, Arch Linux |
| Rust | 1.100.1, host `x86_64-pc-windows-msvc` |
| `just` | 1.59.0 |
| Assets | `C:/Users/Ander/Documents/GIT/goldrust/assets` (Steam AppID 70) |
| C/C++ reference build | Xash3D + hlsdk, Linux x86_64 in `build/`; MSVC x86 in `vendor/*/build-msvc-x86/` |
| MSVC | Build Tools 2022 in `C:\BuildTools` (MSVC 14.44, SDK 10.0.26100), x86 tools present |
| SDL2 for the x86 engine | `build/sdl2/SDL2-2.30.9` (downloaded development tree, not in Git) |

The i686 Linux build is not viable on Arch (`multilib` lacks `lib32-sdl2` and
`lib32-mpg123`). Numeric parity uses an **MSVC x86** build on Windows
(ADR-004, ADR-007), produced by `scripts/build-reference-x86.ps1`.

### 7.2 Commands confirmed on the current tree

```bash
cargo fmt --all -- --check                     # pass
cargo clippy --workspace --all-targets -- -D warnings   # pass
cargo nextest run --workspace --no-tests=pass   # workspace tests pass
cargo deny check                               # pass
cargo audit                                    # pass
```

```bash
HL_ASSETS_DIR="C:/Users/Ander/Documents/GIT/goldrust/assets" \
  cargo nextest run --workspace --no-tests=pass   # asset tests included
```

`just check` runs `fmt-check`, `lint`, `test`, `deny` and `parity`. It fails
only at `parity`, because no oracle trace exists yet; the harness reports each
scenario as `blocked` instead of passing. That failure is intentional and must
not be silenced.

MSVC x86 reference build (native Windows, Git Bash calls PowerShell):

```bash
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-reference-x86.ps1 \
  -MsvcVersion "msvc 17.14" \
  -Sdl2Path "$PWD/build/sdl2/SDL2-2.30.9"
# -GameOnly builds hl.dll and client.dll only
# -NoConfigure reuses the last configure
```

The helper imports `vcvars32`, builds hlsdk-portable for x86 and then Xash3D
FWGS with `--enable-soft --disable-gl` (the software renderer avoids a GL
context, and the array of renderer names cannot be empty). It writes only to
`vendor/*/build-msvc-x86/` and `build/hlsdk-stage-x86/`.

Reference C/C++ build (WSL/Linux):

```bash
wsl -d archlinux -- bash scripts/build-all.sh
wsl -d archlinux -- bash scripts/smoke-dedicated.sh c1a0
wsl -d archlinux -- bash scripts/smoke-client-xvfb.sh c1a0
```

`XASH3D_BASEDIR` selects the assets. `-basedir` is not a Xash3D FWGS flag.

---

## 8. Testing and parity infrastructure

### 8.1 What exists

- Unit tests next to the code in `hl-math`, `hl-physics`, `hl-formats`.
- `crates/hl-formats/tests/assets_smoke.rs`: parses every local map, WAD,
  PAK, sprite, model and sound. It skips with a message when
  `HL_ASSETS_DIR` and `assets/` are absent. It never downloads anything.
- Measured output from that test on this machine: 125 maps with 12,830
  embedded textures, 9 WADs with 3,648 mip textures, 384 sprites with 1,578
  frames, 2,542 WAV files, 0 PAK files, and 323 model files with 27 animation
  groups, 3,286 bones, 2,455 sequences, 1,387 textures and 128,682 triangle
  corners (one pre-release version 9 model, `doctor.mdl`, is skipped as
  Xash3D does).
- `crates/hl-physics/tests/real_maps.rs`: 8 tests over every local map. Measured
  on this machine: 125 maps parsed, 124 with an `info_player_start`, 123/124
  standing spawn hulls free (`c1a1b.bsp` really stores its spawn inside
  geometry, confirmed with an independent Python reader), 91 maps with a
  ladder brush, 39 maps with water (3,459 water samples), 8 brush submodels,
  world/floor/wall/ceiling traces, duck hull on a real floor and the duck-hull
  regression test. A missing asset directory makes them skip with a message;
  a skip is not verification.
- `cargo-deny` and `cargo-audit` policies in `deny.toml`.

### 8.2 What does not exist

- Oracle traces for seven scenarios (jump, land, wall, strafe, backward, bunny
  hop, crouch). Jump input through Xvfb did not reach the game: no `IN_JUMP`
  appeared in any recorded cmd, so no jump trace is committed.
- `parity/configs/` (clean reference `config.cfg`), required by ADR-008 before
  a reference run counts. The current captures use the user's copied
  `config.cfg` bindings for `+forward`/`+duck`.
- Water, ladder and crouch-under-ceiling scenarios that need a chosen spot on
  a map (the runner accepts `spawn x y z`, the spots are not selected yet).
- Fuzzing targets, benchmarks, Miri runs, sanitizer runs.
- CI.

### 8.3 Parity infrastructure (format, capture and comparison)

`traces/FORMAT.md` (v1) defines a CSV trace with a `# key=value` metadata
header and one row per tick: `tick`, origin, velocity, angles, `buttons`,
`onground`, `waterlevel`, `ducking`, `movetype`, `onladder`, `touched` and an
FNV-1a `checksum` over the origin and velocity bits. Integers and flags match
exactly; floats use 0.01 unit by default. A divergence is a bug, a mechanic or
unknown — never silently accepted.

- `parity/escenarios/*.scn`: 9 deterministic scenarios (stand, walk both ways,
  strafe, jump, land, wall, bunny hop, crouch). Input is a tick range plus
  actions, never wall-clock time.
- `hl-physics/src/bin/hl-pmtrace.rs`: `run` plays a scenario on a real map,
  `import` formats an oracle capture as a v1 reference trace, `replay` feeds
  the oracle's usercmds to the Rust step, and `compare` diffs two traces with
  the format's tolerance rules. The derived `checksum` counts bit-level drift
  but does not fail the tolerance check.
- `parity/run_parity.sh`: runs every scenario and prints `passed`, `failed`,
  `blocked` or `skipped`; it exits 1 unless every scenario is `passed`.

### 8.4 Oracle capture pipeline (ADR-013)

```text
copy of hlsdk-portable + patches/0001-oracle-pmove-trace.patch
  -> hl_amd64.so with an opt-in hook at the end of PM_Move
copy of xash3d-fwgs + patches/0002-oracle-cmd-inject.patch
  -> engine that feeds SV_RunCmd one script row per authoritative move
  -> Xvfb client on c1a0, +host_framerate 0.05
  -> traces/raw/<name>.oracle.csv  (start state, movevars, cmds, state)
  -> hl-pmtrace verify-input  (every row consumed once)
  -> hl-pmtrace import -> traces/reference/<name>.csv
  -> hl-pmtrace replay -> traces/goldrust/<name>.csv
  -> hl-pmtrace compare / parity/run_parity.sh
```

Commands (on Windows; the capture runs inside WSL):

```bash
bash scripts/oracle/capture_all.sh stand_still walk_forward
bash scripts/oracle/import_all.sh
HL_ASSETS_DIR=... ./parity/run_parity.sh
```

The input is `traces/scripts/<name>.oracle.csv`, expanded from the scenario by
`hl-pmtrace script`. No key press, window focus or frame timing is involved;
`autojump` rows press jump only while the server reports the player on the
ground. A capture that does not consume its script is rejected.

The hook records only `pmove->server` calls, so the trace is server-authoritative
and client prediction is not recorded twice. The swap of
`assets/valve/dlls/hl_amd64.so` is reverted by a trap even when the run fails.

Measured results on 2026-12-09 (`c1a0`, Linux x86_64 reference build, 50 ms
ticks):

| Scenario | Ticks | Result |
|---|---|---|
| `stand_still` | 120 | within 0.01 |
| `jump` | 100 | within 0.01; 1 tick differs at bit level |
| `land` | 160 | within 0.01 (falls 32 units, lands) |
| `strafe` | 160 | within 0.01; 16 ticks differ at bit level |
| `crouch` | 200 | within 0.01 (92 ducked ticks) |
| `walk_forward` | 120 | failed at tick 8 |
| `wall` | 240 | failed at tick 8 |
| `walk_backward` | 120 | failed at tick 26 |
| `bhop` | 200 | failed (autojump pressed on 15 ticks) |

Every one of the nine captures passed `verify-input`: the server consumed each
script row exactly once with the requested `msec`, buttons and axes.

First remaining divergence (`walk_forward`, `wall`): tick 8 at `x` 354. The
reference player is pushed up and back by a brush-model entity in the spawn
corridor (velocity goes from `(-320,0,0)` to `(-64,0,108)`, `onground` -1,
plane normal about 30 degrees); the Rust collision world holds only the world
model, so its player walks straight through. `walk_backward` meets the same
kind of brush at tick 26, `bhop` after it. Fixing it needs brush-model hulls
and moving entities, which `hl-physics` does not model yet.

Limits: the capture uses the Linux x86_64 build, not MSVC x86, so a bit-level
difference is expected and is reported. Reference runs still need a versioned
clean config (ADR-008).

---

## 9. Implementation status

### 9.1 Implemented and verified

- Workspace builds; formatting, clippy, tests, `cargo-deny` and `cargo-audit`
  pass on the current tree.
- BSP v30 parsing of all 15 lumps, entity text, embedded mip levels.
- MDL studio v10 parsing of the header, bones, bone controllers, hit boxes,
  sequence groups, sequences with events and pivots, textures with pixels and
  palette, skin families, body parts, models, triangle command streams,
  vertices, normals and attachments; plus the `IDSQ` sequence-group files.
- WAD3 lumps, mip textures and palettes; PAK directory and entries; SPR v1/v2
  including groups; WAV RIFF with `cue ` loops.
- `hl-math` angle/matrix conventions (including the `AngleMatrix` transpose
  relation) and the pure `pm_shared` functions listed in §6.2.
- Hull collision over nodes and clip nodes (`hull`, `bsp`): hull 0 is built
  from the node lump (`Mod_MakeHull0`), hulls 1 to 3 from clip nodes, with
  `player_mins`/`player_maxs` per hull; the world is entity 0 in every trace.
- `PM_WalkMove` with stair stepping (`walk`), `PM_FlyMove` and the touch list
  on synthetic worlds, and the complete `PM_PlayerMove` order
  (`player_move`) with parameter checks, timers, categorization, ladder
  detection, duck, dispatch, gravity, water jump, jump, friction, air and walk
  movement and the final `FL_ONGROUND`.
- `PM_InWater`, `PM_CheckWater` and `PM_WaterMove` (`water`), tested with
  synthetic water worlds (levels 1 to 3, drag, sink drift and currents).
- `PM_Ladder` and `PM_LadderMove` (`ladder`): ladder detection through the
  point hull, trace-based attachment, climb speed, friction, lateral input,
  jump-off and detachment.
- `PM_Duck`, `PM_UnDuck`, the duck timer and spline, the hull switch, origin
  drop, blocked standing-up and `PM_FixPlayerCrouchStuck` (`duck`).
  Regression found and fixed in this session: the trace source kept its own
  hull, so a crouching player traced with the standing hull and never moved
  down; `MoveWorld::set_use_hull` now mirrors `pmove->usehull`.
- Entity and brush-model collision (`collision`): box entities, BSP brush
  entities with angle and origin offsets, ignore entities, trace flags, the
  closest hit, start-solid/all-solid, entity index and touch data.
- Phase 1 reference build: Xash3D + hlsdk-portable load `c1a0`, move, shoot,
  save and load on Linux x86_64.

### 9.2 Implemented but unverified against the oracle

- All movement formulas. They reproduce the source formulas and pass unit and
  real-map tests, but no numeric comparison with the original exists yet: the
  oracle capture is blocked (§8.3).
- The complete player step on real maps: walking, jumping, wall stop, ducking
  and standing up were run through `hl-pmtrace` on `c1a0` and looked plausible
  (the crouch origin drops exactly 18 units and returns), but plausible is not
  parity.

### 9.3 Partially implemented

- `hl-formats`: no DEM.
- Player movement: every step function exists, but `PM_CheckStuck` and the
  54-offset stuck table, studio hitboxes, `SOLID_CUSTOM` sweeps, step sounds,
  decals and triggers are outside the crate and documented as such.
- Oracle: the x86 build works; the capture hook does not exist.

### 9.4 Planned

- Trace format, capture tool, parity harness (H2/H3).
- VFS and resource layer, console/cvars, input, sound, host loop (H6).
- Game rules, entities, weapons, NPCs, triggers, save/load (H7).
- Renderer (H8).
- Single binary without FFI (H9).
- Non-mechanic bug fixes and measured optimisation (H10).
- Multiplayer (H11, optional).

### 9.5 Blocked

- Brush-model collision: the four failing scenarios need hulls for `func_wall`
  and moving `func_door` entities in the Rust collision world.
- MSVC x86 oracle traces: the capture pipeline uses the Linux x86_64 build. An
  x86 capture needs the same two patches applied to the x86 tree and a way to
  run the GUI engine headless.
- Engine FFI design: needs the exact SDK struct layouts confirmed from the
  vendor headers (analysis task, not started).

---

## 10. Known bugs, limitations and technical debt

- `hl-bin` is a stub. `just run` cannot start a game.
- `just check` is red because `just parity` exits with status 1 (every
  scenario is `blocked`).
- `vendor/*/build-msvc-x86/` holds the x86 reference build; `build/sdl2/` holds
  the downloaded SDL2 development tree. Both are git-ignored and must be rebuilt
  with `scripts/build-reference-x86.ps1` on another machine.
- No CI. Hooks only run when `core.hooksPath` is set locally.
- `rust/` is an obsolete Phase 1 skeleton. The workspace is at the root
  (ADR-009). Do not add code there.
- `docs/assets-manifest.txt` contains hashes of the user's assets. It is
  generated locally; keep asset contents out of Git.
- Phase 1 warnings not yet triaged: `SV_LoadProgs: couldn't get physics API`,
  missing optional Xash3D client exports (`HUD_GetRenderInterface`,
  `HUD_ClipMoveToEntity`, `IN_ClientTouchEvent`, `HUD_GetSoundInterface`,
  `Voice_StartChannel`), `hud.txt` length mismatch, missing `gfx/shell`
  images, and GoldSrc cvars that Xash3D does not implement.
- hlsdk-portable `master` applies fixes that the user's Half-Life 1.1.2.2 may
  not have. Every difference must be classified before it is copied into Rust.
- `hl-formats` accepts any WAD mip texture up to 2048×2048 because the retail
  `halflife.wad` contains 320×160 textures.
- Sprite v2 stores `boundingradius` as `f32` on disk; Xash3D declares it as
  `int32_t`. The parser follows the bytes, not the C declaration.
- BSP mip offsets of zero are valid; the engine regenerates those levels.
- MDL skin textures store raw pixels only (no mip levels); a 768-byte palette
  follows each texture, as `ref/gl/gl_studio.c` expects.
- MDL triangle data is a stream of strips and fans, each introduced by a signed
  vertex count and closed by a zero; `numtris` counts triangles, not commands.
- MDL table offsets are relative to the start of the file (Xash3D adds
  `mod_base` to each one).
- `doctor.mdl` is studio version 9; Xash3D rejects it, and so does the parser.
- `c1a3d.bsp` contains Latin-1 entity text; the parser exposes raw bytes and a
  lossy string.
- Tooling not installed yet: `cargo-criterion`, `cargo-fuzz`,
  `cargo-llvm-cov`, `cargo-flamegraph`, `cargo-udeps`, `cbindgen`,
  `bindgen-cli`.

---

## 11. Accepted decisions

Summaries only; full records are in [`docs/decisiones.md`](docs/decisiones.md).

| ADR | Decision |
|---|---|
| 001 | Repository on Windows; Linux build in WSL2 Arch; MSVC x86 for parity |
| 002 | `vendor/` as submodules with `ignore = all` |
| 003 | Copy `valve/` to ignored `assets/`; never write to Steam |
| 004 | x86_64 Linux first for a playable base, then MSVC x86 for parity |
| 005 | Repository root is the project root |
| 006 | CSV/JSON traces are versioned; demos and raw dumps are ignored |
| 007 | Parity build is MSVC x86 on Windows |
| 008 | Clean, versioned config for deterministic tests |
| 009 | Rust workspace at the repository root (`crates/`) |
| 010 | The agent captures oracle traces; the user supplies only assets |
| 011 | Trace format v1: one CSV per scenario with a metadata header (proposed for review; see §8.3) |

Recommendations that are **not** accepted decisions yet. Confirm them with the
user and record ADRs before implementation:

- **Window, input and audio**: SDL2. It matches Xash3D, so timing, focus,
  gamepad and fullscreen behaviour are easier to reproduce. Alternative:
  `winit` + `cpal` (pure Rust, but timing and input must be reimplemented).
- **Renderer**: classic OpenGL through `glow`, with screenshot comparison
  against the original. Alternative: `wgpu`, which needs manual reproduction
  of legacy blending and palette behaviour.
- **Trace fields**: the physics-only v1 columns are in `traces/FORMAT.md` and
  implemented. Gameplay columns (`health`, `armor`, `weapon`, `ammo`,
  `entity_count`) wait for `hl-game`; they extend v1, they do not replace it.
- **Oracle capture**: a hook applied from `patches/` versus a usercmd replay
  tool. Needs a decision before code.
- **Start-up**: immediate main menu, no Valve or Sierra videos. Proposed flags:
  `hl-rs [--assets <path>] [--dev] [--map <name>] [--new-game] [--load <slot>]`,
  where `--map c1a0` starts that map, `--new-game` starts `c0a0`, and
  `--assets` overrides `HL_ASSETS_DIR` and `config.local.toml`.
- **Save format**: a native versioned format first, with import of original
  `.sav` files as an H7 parity goal. Byte-compatible saves from the start is
  the alternative.
- **Threading**: a deterministic single-thread simulation first; parallelise
  only independent work.
- **Packaging**: one `.exe` plus the user's assets, with no DRM or installer.

---

## 12. Open architectural questions

1. **Window/input/audio stack**: SDL2 (same as Xash3D, easier parity) or
   `winit` + `cpal`. Recommendation: SDL2.
2. **Renderer**: classic OpenGL through `glow` (closer to GoldSrc fixed
   pipeline) or `wgpu`. Recommendation: `glow`, with screenshot comparison.
3. **Save format**: native versioned format first, import of original `.sav`
   as a parity goal, or byte-compatible saves from the start.
4. **Trace format details**: v1 is implemented (physics columns, 0.01 unit,
   100 ms). Remaining: gameplay columns and the oracle capture method.
5. **FFI end state**: how long the C game library stays, and which engine
   interfaces become Rust traits first.
6. **Determinism strategy**: how to handle x87 versus SSE rounding between the
   MSVC x86 oracle and the Rust build.
7. **Asset virtual filesystem**: overlay order for `valve/`, PAK contents,
   `extras.pk3` and loose files.

---

## 13. Long-term migration strategy

The port moves from leaves to root. Each stage has a measurable exit
criterion, and each stage keeps the previous system runnable.

### Stage 0 — Oracle baseline (H2, H3)

Prerequisites: MSVC x86 build of Xash3D + hlsdk; clean config; trace format;
capture script; comparison tool.

Work: define the trace format, capture original and reference-build traces for
fixed input sequences, catalogue every difference as bug, mechanic or unknown.

Exit: a reproducible trace pair per scenario and a parity report that names
each difference.

Why first: every later stage needs a ground truth. Without it, "port done"
means nothing.

### Stage 1 — Leaf libraries (H4)

Already done: BSP, WAD, PAK, SPR, WAV, MDL, maths. Remaining: DEM.

Dependencies: none beyond `hl-math`. Exit: all local asset files parse, with
unit tests and fuzzing, and no panics on corrupt input.

### Stage 2 — Movement and collision (H5)

Add hull collision from BSP clip nodes and planes, then `PM_WalkMove`,
ladders, water, duck state and the touch/step side effects.

Dependencies: Stage 0 traces; `hl-formats` BSP tables; `hl-math`.

Exit: per-tick origin, velocity and ground state match the oracle in walking,
jumping, bunny hopping, ladder and water scenarios.

### Stage 3 — Engine subsystems (H6)

Order: VFS and resource loading → console and cvars → input and window →
sound → host loop and server/client scheduling. Keep the C game library
through FFI until Stage 4 can replace it.

Dependencies: Stage 1 formats; the SDK interface layouts; a decision on
SDL2/`winit`.

Exit: the Rust engine loads a map and runs the C game library with identical
observable behaviour.

### Stage 4 — Game code (H7)

Entity model and spawning, weapons, damage, NPC AI, triggers, game rules,
client HUD and save/load.

Dependencies: a stable engine-game interface (traits plus a thin C ABI shim);
Stage 0 behaviour catalogues per subsystem.

Exit: complete campaign playable on Rust game code, with save/load parity.

### Stage 5 — Renderer (H8)

World surfaces, lightmaps, palette, transparency, sprites, studio models, HUD
and menu. Compare screenshots against the oracle with a fixed camera and
configuration.

Dependencies: VFS and BSP/WAD/MDL/SPR parsers; renderer-stack decision.

Exit: screenshot comparison within a declared tolerance; no gameplay change.

### Stage 6 — Single binary (H9)

Replace the FFI boundary with native Rust interfaces, link one binary, remove
`hl-ffi`.

Dependencies: Stages 3–5 complete.

Exit: `hl-rs` starts, plays the campaign to the end and saves/loads without any
C/C++ game or engine library.

### Stage 7 — Hardening (H10) and multiplayer (H11)

Fix non-mechanic bugs with regression tests, then optimise with benchmarks.
Multiplayer stays optional and out of the first release.

---

## 14. Immediate next milestones

1. **Oracle capture (H2).** Decide and implement the per-tick capture from the
   x86 reference build (patched hook or usercmd replay), then capture the nine
   scenarios and turn `blocked` into `passed`.
2. **Scenario coverage (H2/H5).** Choose map spots for water entry, ladder
   climbing and crouching under a ceiling; extend the runner if a scenario
   needs more input than buttons and a speed.
3. **DEM parser (H4).** Read the demo directory and message stream.
4. **SDK layout audit.** Confirm `enginefuncs_t`, `cl_enginefunc_t` and export
   names from the vendor headers before any FFI work.
5. **Decide SDL2 and `glow`** with the user, then record the next ADRs.

Do not start `hl-engine`, `hl-game` or `hl-render` before their prerequisites
in §13 are met.
