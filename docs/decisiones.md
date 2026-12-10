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
documented in `AGENTS.md` and its licence is audited.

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
The first captures used X11 key presses as input, which never produced
`IN_JUMP` (no recorded cmd carried bit 2), so ADR-014 replaces that input path.

---

## ADR-014 — Scripted usercmds: inject in `SV_RunCmd`, not in the client

**Date:** 2026-12-09
**State:** accepted (replaces the keyboard input path of ADR-013)

**Context.** A capture needs exact, repeatable input. The client under Xvfb
did not deliver `IN_JUMP` from either the space key or `+jump`, and even when
a key worked, the timing and the resulting `msec` values were wall-clock. The
usercmd is created by the client (`CL_CreateCmd`), sent to the server and parsed
in `SV_ExecuteClientMessage`; `SV_RunCmd` then copies it and calls
`pfnCmdStart`, `SV_SetupPMove` and `pfnPM_Move(pmove, true)`. The `const`
pointer given to `pfnCmdStart` is therefore not a place to write.

**Decision.** Patch a **copy** of `vendor/xash3d-fwgs` (patches/0002, applied by
`scripts/oracle/patch_sv_pmove.py`) so `SV_RunCmd` overwrites its own **mutable**
`usercmd_t` from `traces/scripts/<name>.oracle.csv`:

- After the long-command split and before `SV_SetupMoveInterpolant`,
  `pfnCmdStart` and `SV_SetupPMove`. One script row therefore maps to exactly
  one authoritative `PM_Move`, and the game callbacks see the same command.
- Every field is set (`msec`, `buttons`, `forwardmove`, `sidemove`, `upmove`),
  so client timing, key bindings and the user's config cannot leak in.
- `autojump` rows ask the injector to press `IN_JUMP` only while the **server's**
  `FL_ONGROUND` is set, so bunny hop input follows the real server state.
- `spawn_z` in the header offsets the player's origin before the first move.
- When the last row is consumed the injector writes
  `build/oracle/<name>.done` (`consumed=`, `rows=`) and quits the process, so
the trace ends exactly where the script ends.
- The hook is off unless `GOLDRUST_ORACLE_SCRIPT` is set; a malformed row, a
  missing file or an empty script calls `Sys_Error` instead of running on.

**Alternatives.** Input through X11 (unreliable, no jump). Changing the
`const` pointer in `pfnCmdStart` (undefined behaviour; the engine passes the
same object to `SV_SetupPMove`). Client-side prediction injection (wrong
client).

**Consequences.** `hl-pmtrace script` expands a scenario with the same code
that runs the Rust step, so both sides get identical input.
`hl-pmtrace verify-input` compares every scripted row with the cmd the server
recorded, and `import_all.sh` refuses a capture that fails the check. Results
on c1a0: `stand_still` (120 ticks) and `jump` (100 ticks) match within 0.01;
`walk_forward` and `wall` diverge at tick 8, where the reference player is
pushed by a brush-model entity (a `func_door` all 3 versions of the map place
in the spawn corridor) that the Rust collision world does not contain.
