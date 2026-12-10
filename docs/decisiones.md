# Decision records (ADR)

Format: each decision states context, decision, alternatives and
consequences. Decisions with legal implications are marked
`PENDING HUMAN REVIEW`.

---

## ADR-001 — Platform: Windows 11 + WSL2 (Arch) + MSVC x86

**Date:** 2026-12-09
**State:** accepted

**Context.** The original project prompt assumes Ubuntu 22.04+. The real
machine is Windows 11 Pro x64 (16 threads, 7.6 GB in WSL, 48.5 GB free on
`C:`), with WSL2 and one installed distribution: **Arch Linux**, not Ubuntu.
MSVC Build Tools 2022 is in `C:\BuildTools`; Rust 1.98/1.99, Node 24/26,
CMake, GCC 16, clang and Java 21 are available in WSL.

**Decision.**

- The **repository** lives on Windows: `C:\Users\Ander\Documents\GIT\goldrust`
  (WSL path `/mnt/c/Users/Ander/Documents/GIT/goldrust`). The user can then use
  Windows Git tools and GUI clients.
- The **Linux build** (engine + game DLL, fuzzing, sanitizers, `nextest`,
  `valgrind`) runs inside WSL2 Arch.
- The **Windows x86 MSVC build** is the parity counterpart to the original
  `hl.exe` (same ABI and compiler family as the oracle).
- **Assets** are read or copied from the user's Steam installation, never from
  the internet.

**Rejected alternatives.**

- Install Ubuntu in WSL: closer to the prompt, but adds 2–3 GB and another
  environment; Arch already provides a modern toolchain. It can be added later
  if Arch multilib becomes a problem.
- Native Windows build only: loses `valgrind`, sanitizers and convenient
  `cargo nextest`/fuzz support.

**Consequences.**

- `[multilib]` must be enabled in Arch for 32-bit targets.
- I/O through `/mnt/c` is slower than a native Linux filesystem; acceptable at
  this project size.
- Two compilers means that floating-point differences (x87 versus SSE) must be
  documented in Phase 3.

---

## ADR-002 — `vendor/` as Git submodules with `ignore = all`

**Date:** 2026-12-09
**State:** accepted

**Context.** xash3d-fwgs, hlsdk-portable, halflife and ReHLDS must be pinned to
exact commits without polluting the repository with their code or build
artefacts.

**Decision.** The four repositories are **submodules** in `vendor/`, with
`ignore = all` in `.gitmodules` so their dirty or untracked files are not
reported. Our changes go to `patches/`, never inside a submodule.

**Alternatives.** Ignored clones plus a lockfile (`bootstrap.sh`) also work,
but submodules pin the commit natively and
`git submodule update --init --recursive` is the standard command.

**Consequences.** Cloning needs network access and `--recursive`; this is
documented in the README.

---

## ADR-003 — Assets: local copy, not a link to Steam

**Date:** 2026-12-09
**State:** accepted

**Context.** The engine must write to the game directory (configs, saves), and
we want to replace `dlls/hl.so` with our build. Writing into the user's Steam
installation is unacceptable.

**Decision.** Copy `valve/` (about 538 MB) to `assets/valve/` with `robocopy`
and work on the copy. `assets/` is in `.gitignore`. A manifest with sizes and
hashes is generated in `docs/assets-manifest.txt` (hashes only).

**Alternatives.** A junction or symlink to Steam saves 538 MB but risks
modifying the installation and breaks reproducibility. A read-only overlay is
more complex.

**Consequences.** 538 MB extra on disk; in exchange, Steam stays untouched and
we can iterate on `assets/` safely.

---

## ADR-004 — Build order: x86_64 playable first, then i686 for parity

**Date:** 2026-12-09
**State:** accepted

**Context.** The oracle (`hl.exe`) is a 32-bit x86 binary compiled with MSVC.
Bit-exact parity depends on floating-point precision (x87 versus SSE) and
rounding.

**Decision.** Phase 1 validates the base with **x86_64** (the shortest and most
stable path: native SDL2, freetype and opus, no multilib). Once it works, add
the **MSVC x86** build to compare against the original. The parity suite runs
on MSVC x86, not x86_64.

**Finding (2026-12-09).** i686 Linux as-is is not viable on Arch: `multilib`
does not package `lib32-sdl2` or `lib32-mpg123`. Options: build 32-bit SDL2 by
hand, add an Ubuntu/Debian WSL distribution, or use MSVC x86. MSVC x86 is
chosen (ADR-007) because it is also the oracle's compiler.

**Consequences.** Two configurations to maintain (Linux x86_64 for iteration
and tools; Windows x86 for parity). Scripts must be parameterised.

---

## ADR-005 — Project location: repository root is the project root

**Date:** 2026-12-09
**State:** accepted

**Context.** The prompt proposes `~/hl-rust/` with subdirectories. The user
already has a Git repository named `goldrust`.

**Decision.** Use the repository root as `hl-rust/`: `vendor/`, `assets/`,
`analysis/`, `traces/`, `parity/`, `rust/`, `scripts/`, `patches/`, `docs/`.
No extra nesting level.

---

## ADR-006 — Traces: versionable CSV; demos and dumps outside Git

**Date:** 2026-12-09
**State:** accepted (concrete format in Phase 2)

**Context.** `.dem` demos can contain asset-derived data and are large. Per-frame
state CSV files are small and auditable.

**Decision.** `traces/**/*.csv` and `*.json` are versioned; `traces/demos/` and
`traces/raw/` are ignored. The format is specified in `traces/FORMAT.md`
(Phase 2).

---

## ADR-007 — x86 parity build: MSVC x86 on Windows

**Date:** 2026-12-09
**State:** accepted (implementation in Phase 2)

**Context.** The oracle is `hl.exe` (PE x86, MSVC). Arch multilib cannot build
i686 Xash3D/hlsdk with SDL2 (`lib32-sdl2` and `lib32-mpg123` are missing).

**Decision.** The parity build is **Xash3D FWGS + hlsdk-portable compiled with
MSVC x86** (Build Tools 2022, `-A Win32`), running on Windows with the user's
assets. The Linux x86_64 build remains for development, fuzzing, sanitizers
and `nextest`; it is not used for numeric parity.

**Alternatives.** Add Ubuntu WSL and use `libsdl2-dev:i386` (closer to the
prompt, but another environment and not the oracle compiler); build SDL2 i686
from source (fragile).

**Consequences.** Windows dependencies must be solved (SDL2 dev for MSVC,
possibly through vcpkg or the official libsdl.org binary). This will be
documented in Phase 2.

---

## ADR-008 — Clean configuration for deterministic tests

**Date:** 2026-12-09
**State:** accepted

**Context.** The `valve/` copy includes the user's `config.cfg` and `SAVE/`
files. Those values (sensitivity, binds, graphics cvars) change the client and
are not reproducible.

**Decision.** For Phase 2/3, parity scenarios use a reference `config.cfg`
versioned in `parity/configs/` and start with `-nowriteconfig`, so user state
cannot contaminate traces. Personal saves are not used.

---

## ADR-009 — Rust workspace at the root (`crates/`), not in `rust/`

**Date:** 2026-12-09
**State:** accepted; replaces the `rust/` part of ADR-005

**Context.** ADR-005 kept the repository root as the project root, but the
Cargo workspace had been planned inside `rust/`. The governance prompt defines
`Cargo.toml` at the root and crates in `crates/hl-*`. Keeping `rust/` would
duplicate manifests and confuse agents.

**Decision.** The workspace lives at the root:

- `Cargo.toml` (workspace, `resolver = "3"`, edition 2024);
- crates in `crates/hl-{formats,math,physics,net,game,engine,render,ffi,bin}`;
- `rust-toolchain.toml`, `deny.toml` and `justfile` at the root.

The content of `rust/` is a Phase 1 legacy directory and is neither used nor
extended.

**Alternatives.** Keep `rust/` as the workspace and leave only documentation
at the root (rejected: more depth, duplicate paths, conflicts with `vendor/`
and `assets/`).

**Consequences.** The README and links had to be updated. `cargo` always runs
from the repository root.

---

## ADR-010 — The agent captures the oracle traces

**Date:** 2026-12-09
**State:** accepted

**Context.** Parity needs traces from the Steam original and from the MSVC x86
build. The user does not want to record them by hand and supplies only the
purchased assets.

**Decision.** The agent handles:

- REA/Ghidra setup and the MSVC x86 build when needed;
- automated trace capture with deterministic scenarios and inputs;
- documentation of the procedure in `traces/FORMAT.md` and `parity/README.md`.

The user supplies only the local asset copy (Steam AppID 70) and decides on
questions that need confirmation (licences, mechanics, destructive
operations).

**Consequences.** The agent may install tools and download development
binaries while disk space allows, but never Valve assets. Every new tool is
documented in the project notes and its licence is audited.

---

## ADR-011 — Trace format v1: one CSV per scenario with a metadata header

**Date:** 2026-12-09
**State:** `PENDING HUMAN REVIEW` (implemented and reversible)

**Context.** ADR-006 accepted versioned CSV/JSON traces and left the concrete
format to Phase 2. The comparison only needs per-tick physics state, but the
tooling must stay readable and diffable in Git.

**Decision (proposed).** One file per scenario, `traces/<source>/<scenario>.csv`.
A `# key=value` header carries `hl-pmtrace=v1`, `map`, `scenario`, `msec` and
`source`; the next line is the column header; then one row per tick with
`tick`, origin, velocity, angles, `buttons`, `onground`, `waterlevel`,
`ducking`, `movetype`, `onladder`, `touched` and an FNV-1a `checksum` over the
origin and velocity `f32` bits. Full text: `traces/FORMAT.md`.

Comparison: integer and flag columns exact; float columns within `--tol`
(default 0.01 unit).

**Alternatives.** Metadata as a separate JSON file (the earlier sketch): two
files per scenario and a JSON parser in a dependency-free crate. Binary or
MessagePack traces: smaller, not reviewable in a diff.

**Consequences.** The metadata lives inside the CSV, so the file is
self-describing and a single `git diff` shows both the scenario and the
numbers. Gameplay columns (`health`, `armor`, `weapon`, `ammo`,
`entity_count`) extend v1 when `hl-game` exists. Review can reject this format
before more scenarios are captured.

---

## ADR-012 — The MSVC x86 reference build is a script with a local SDL2 tree

**Date:** 2026-12-09
**State:** accepted

**Context.** ADR-007 chose MSVC x86 for the parity reference but left the
Windows dependencies open. The machine has Build Tools 2022 in `C:\BuildTools`
with x86 tools and SDK 10.0.26100, but no SDL2 development files.

**Decision.** `scripts/build-reference-x86.ps1` imports `vcvars32` and builds
hlsdk-portable and Xash3D FWGS for x86. It needs a 32-bit SDL2 development
tree, downloaded from the official libsdl.org release into `build/sdl2/`
(git-ignored). The engine is configured with `--enable-soft --disable-gl`:
no GL context is needed, and disabling every renderer leaves `ref_common.c`
with a zero-length renderer-name array (MSVC C2466).

**Alternatives.** MinGW x86 (a different compiler family from the oracle),
vcpkg (another dependency manager for one library), building SDL2 from source
(slow for no benefit).

**Consequences.** Verified output: `hl.dll` and `client.dll` (PE32 i386),
`game_launch/xash3d.exe`, `engine/xash.dll`, `engine/xash_ded.dll` and
`filesystem/filesystem_stdio.dll` (PE32 i386). The script rebuilds everything
from a clean checkout; nothing is copied into the Steam installation.

---

## ADR-013 — Oracle capture: opt-in hook on a copy of hlsdk-portable, replay comparison

**Date:** 2026-12-09
**State:** accepted (implementation path; supersedes the "missing hook" note)

**Context.** The authoritative player step runs in the game library: the server
calls `svgame.dllFuncs.pfnPM_Move(pmove, true)`, which is `PM_Move` from
`pm_shared.c` (hlsdk-portable). Client prediction calls the same function with
`server = false`. The Windows engine is a GUI subsystem binary and cannot be
driven through stdin, so the capture had to move out of the trace-file guessing
stage.

**Decision.**

- Add a small hook at the end of `PM_Move` in a **copy** of hlsdk-portable
  (`patches/0001-oracle-pmove-trace.patch`, applied by
  `scripts/oracle/patch_pm_shared.py`). `vendor/` is never edited.
- The hook is off unless `GOLDRUST_ORACLE_PATH` is set, so the same build plays
  normally. It records only `server = true` calls, so client prediction is not
  duplicated.
- It writes `traces/raw/<name>.oracle.csv`: start state, movevars, and per tick
  the usercmd (msec, buttons, movement axes, command view angles) plus the
  post-move state (origin, velocity, angles, ground, water, duck, movetype,
  ladder, touched entities).
- `hl-pmtrace import` writes the v1 reference trace; `hl-pmtrace replay` feeds
  the **same usercmds** to the Rust step from the recorded start state. Input
  timing on the oracle side is therefore irrelevant.
- Capture runs the Linux x86_64 reference build under Xvfb with
  `+host_framerate 0.05`; the server chops commands longer than 50 ms, so 50 ms
  is the usable fixed tick.

**Alternatives.** Driving the MSVC x86 client (needs a desktop and reliable
window input; the Linux headless path is reproducible). Recording demos (no
demo files and no per-tick `pmove` state). A standalone C movement harness
(duplicates the BSP loader and the trace code, so it would test a copy, not the
engine).

**Consequences.** The traces are server-authoritative and reproducible. They
come from the x86_64 reference build, not from MSVC x86, so low-order float
differences are possible and must be reported as such; two scenarios already
match within 0.01. The capture needs WSL, Xvfb and xdotool; the run swaps
`assets/valve/dlls/hl_amd64.so` for the patched build and restores it on exit.
Jump input through Xvfb did not reach the game (no `IN_JUMP` in any cmd), so the
jump scenario is still uncaptured.

---

## ADR-014 — Oracle input: scripted usercmds injected in `CmdStart`

**Status.** Accepted (supersedes the input method of ADR-013).

**Context.** ADR-013 drove the client with `xdotool` under Xvfb. Key events did
not reach the game reliably, so seven of nine scenarios could not be captured.
Retrying key timings does not fix a delivery problem; the input has to enter
the movement path directly.

**Findings (Xash3D FWGS `6889d58`, hlsdk-portable `b562490`).**

- The only server-side caller of `PM_Move` is `SV_RunCmd`
  (`engine/server/sv_pmove.c`). Client prediction uses a different call path.
- `SV_RunCmd` first splits any command longer than 50 ms, then calls the game
  library's `CmdStart(edict, ucmd, seed)`, and only afterwards copies buttons,
  view angles, impulse and the frame time out of that same `ucmd` (into the
  edict, then `SV_SetupPMove`). After the move it stores
  `pmove->cmd.buttons` as the next `oldbuttons`.
- Therefore rewriting the `ucmd` inside `CmdStart` changes every consumer
  consistently: `PM_Move` sees the scripted command, the frame time follows its
  `msec`, and `oldbuttons` (which gates repeated jumps) follows the scripted
  buttons. Rewriting `pmove->cmd` inside `PM_Move` instead would leave the
  edict buttons, the view angle and the frame time stale.

**Decision.**

- `patches/0002-oracle-cmd-injection.patch` (generated by
  `scripts/oracle/patch_cmdstart.py`) adds `dlls/goldrust_inject.h` and one
  call at the top of `CmdStart()`. `vendor/` is never edited; the build uses a
  copy, as in ADR-013.
- Opt-in: `GOLDRUST_ORACLE_SCRIPT=<file>` names a `goldrust-script v1` file
  (one command per authoritative tick: msec, buttons, forward/side/up, view
  angles, `autojump`). Without the variable the hook costs one `getenv()`.
- A bad script stops the process with exit code 2 instead of silently playing
  normally, so a capture can never look valid and be wrong.
- `autojump` adds `IN_JUMP` only while the edict has `FL_ONGROUND`, which
  reproduces the closed-loop bunny-hop scenario without simulating on the
  scripting side.
- Scripts are generated from the same `.scn` files the Rust runner reads
  (`hl-pmtrace script`). Commands are 50 ms; a 100 ms scenario tick becomes two
  commands that carry the same input, so the simulated time is unchanged.
- `hl-pmtrace verify-input` proves that the first N commands the original
  `PM_Move` recorded are the N scripted ones.
- Clean reference configuration: `parity/configs/oracle.cfg`, installed by
  `scripts/oracle/stage_game_dir.sh` into a symlink-farm copy of `valve/`
  (config, autoexec, saves removed). The Steam installation is never written.
- Termination: after the last command the library issues `quit` and writes
  `<script>.done`; no window input is involved.

**Verification.** `scripts/oracle/selftest.sh` compiles the original
`pm_shared.c` with the trace hook and the same injection header against a stub
flat world, with AddressSanitizer and UBSan, and checks that all nine
scenarios reach `PM_Move` unchanged, that the scripted jump produces
`IN_JUMP`, a ground transition, vertical velocity and a position change on the
scripted tick, that the bunny hop re-jumps after landing, and that the hook is
off by default and fails loudly on a bad script. The patched game library also
builds in full (`waf build`). This proves the plumbing, **not** parity on a real
map.

**Not verified here.** A capture with the real engine and the user's assets
(`scripts/oracle/capture_scripted.sh`) has not been run; the first real run
should be checked with `hl-pmtrace verify-input` before any comparison.
The MSVC x86 build script does not apply the patches yet.

**Consequences.** The capture no longer needs `xdotool`. Real captures still
need Xvfb because the client creates a GL window. `capture_linux.sh` is kept
but deprecated.

---

## ADR-015 — Runtime map and brush entities in the collision world

**Date:** 2026-12-10
**State:** accepted

**Context.** `hl-physics` could trace against brush entities, but nothing built
them from a real map: `CollisionWorld::from_bsp` added only the world model.
Parity showed the cost: on `c1a0` the player walked through the solid brushes
of the spawn corridor (`walk_forward`, `wall`, `walk_backward`, `bhop`), and
the oracle reported contacts the Rust run never made. Adding the brushes fixed
three of the four scenarios' movement fields at once.

**Decision.**

- `hl-formats::entity` parses the BSP entity lump into key/value blocks, in file
  order, tolerating Latin-1 and NUL padding (`boot_camp.bsp`).
- `CollisionWorld::from_map` builds the world and every solid brush entity:
  `model "*N"` blocks whose class spawns as `SOLID_BSP`, plus ladders
  (`SOLID_NOT` + `CONTENTS_LADDER`, listed in `move_entities`) and
  `func_water` (`CONTENTS_WATER`).
- `PhysEntity::info` is the **entity-lump block index**, not an edict number.
  Block indices are stable; edict numbers depend on what the game library
  removes at spawn time.
- `hl-engine::Map` owns the BSP, the entity blocks and the collision world;
  `hl-game::Game` gives block `n` the game entity id `n`, so a collision contact
  maps straight to a game entity.

**Alternatives.** Build brushes in the game layer (rejected: the physics crate
already owns `physent_t` semantics, and the engine would duplicate the parse).
Use edict numbers now (rejected: not derivable without the game spawn order).

**Consequences.** The trace column `touched` now holds different identifiers on
the two sides: the oracle writes edict numbers, the replay writes block indices.
`walk_forward` and `walk_backward` match in every movement field and fail only
on that column until the game layer reproduces the server's entity numbering.
The `map_brush_entities_enter_the_collision_world` test checks every map.

---

## ADR-016 — DEM support: two variants, Xash3D records parsed

**Date:** 2026-12-10
**State:** accepted, with a documented gap

**Context.** Two demo formats exist in the reference sources. The original
Half-Life engine (and ReHLDS HLTV) writes `HLDEMO` with a 544-byte header;
Xash3D FWGS writes `IDEM` with a 216-byte header. Records differ: Xash3D uses a
one-byte command and self-delimiting payloads, while a Half-Life record embeds
`demo_info_t` (`ref_params_t`, `usercmd_t`, `movevars_t`) before the length.

**Decision.** `hl-formats::dem` parses both headers and directories, validates
every offset, and decodes the Xash3D record stream (`dem_read`,
`dem_jumptime`, `dem_userdata`, `dem_usercmd`, `dem_stop`). `HLDEMO` records
are **not** decoded: returning a guessed structure would invent a layout.
An `HLDEMO` demo still reports its map, game directory, map CRC, tracks and
frame counts.

**Consequences.** Demo playback is out of scope; parsing does not spawn a
server. Completing `HLDEMO` records needs the exact C struct sizes, which
belong with the network protocol work (H6/H7). Tests build both headers
synthetically; no `.dem` file is part of the repository.

## ADR-017 - Touched entities by model name, and scenarios that set spawn and yaw

**Context.** The oracle recorded `physents[ent].info`, the server's edict number,
while the replay recorded the entity-lump block index of its own collision world.
The two differ by whatever the game library removes at spawn time (50 entities on
`c1a0`), so a movement-uniform trace still failed on that column alone. Also, the
single-player start of `c1a0` stands 150 units from the moving `doorbars` door, so
`walk_forward` reached it at tick 8 and `wall` and `bhop` measured the door, not a
wall. The script also could not choose the walking direction: the original client
sends its view angle, and the capture ignored the script's.

**Decision.** Both sides name a touched entity by its **model name**: the oracle
writes `physents[ent].name`, the replay writes `*N` for submodel `N` and
`maps/<map>.bsp` for the world. Model names do not depend on edict order. The
scenario format gained `yaw`; it goes into every scripted usercmd, the game
library copies it into `v_angle`, and the engine hands it to `PM_Move`. Every
scenario now names an explicit `spawn` in the open deathmatch area of `c1a0`,
away from the moving door and from the NPC that stands in that area.

**Consequences.** `parity/run_parity.sh` reports 9 passed, 0 failed. Raw captures
made before this change record edict numbers and must be recaptured; the imported
reference traces are the ones in `traces/reference/`. A scenario that touches
nothing is unaffected. `capture_scripted.sh` now keeps the expanded script in
`traces/scripts/`, so `import_all.sh` can verify every capture against the exact
input that produced it.
