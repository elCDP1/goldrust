# Project progress

Updated: 2026-12-09.

This file is the live project state. Update it at the end of every session
(see `WORKFLOW.md` §7). For the process, rules and full milestones, read
`AGENTS.md`, `WORKSPACE.md` and `WORKFLOW.md`.

## Milestones

| Milestone | State | Evidence |
|---|---|---|
| H0. Structure, governance and environment | **closed** | `AGENTS.md`, `WORKSPACE.md`, `WORKFLOW.md`, 9-crate workspace, `justfile`, hooks, `scripts/check-env.sh`. Tag `checkpoint/h0-estructura-inicial` on `a7c6528`; later fix in `a6ac6d7` |
| H1. Playable C/C++ base | **done (x86_64 and MSVC x86)** | `docs/fase1.md` for x86_64; `scripts/build-reference-x86.ps1` builds `hl.dll`, `client.dll`, `xash3d.exe`, `xash.dll`, `xash_ded.dll` (PE32 i386) on Windows |
| H2. Oracle baseline | **in progress**: 5 of 9 scenarios pass | `patches/0001` (trace hook in `PM_Move`) and `patches/0002` (scripted usercmds in `SV_RunCmd`) capture the server-side step on `c1a0`. `stand_still`, `jump`, `land`, `strafe` and `crouch` match within 0.01; `walk_forward`, `wall`, `walk_backward` and `bhop` hit a brush-model entity the Rust world lacks |
| H3. Catalogued differences | pending | — |
| H4. `hl-formats` | **in progress** | BSP v30, WAD3, PAK, SPR (v1/v2), WAV and MDL (studio v10 plus `IDSQ` groups) with unit tests and validation over 125 maps, 9 WADs, 384 sprites, 2,542 sounds and 323 model files in `assets/`. DEM pending |
| H5. `hl-math` + `hl-physics` | **implementation complete, parity unverified** | `hl-math` complete (14 tests). `hl-physics`: pure `pm_shared` core, complete player step (`PM_PlayerMove` order), hulls from nodes and clip nodes, water, ladders, duck state, entity and brush-model collision, touch list; 83 tests including 8 real-map tests over 125 maps |
| H6. `hl-engine` | pending | — |
| H7. `hl-game` | pending | — |
| H8. `hl-render` | pending | — |
| H9. Single 100 % Rust binary | pending | — |
| H10. Non-mechanic bugs and performance | pending | — |
| H11. Multiplayer (optional) | pending | — |

## State by component

| Component | State | Notes |
|---|---|---|
| Rust workspace | builds (`cargo check --workspace`) | 9 crates; edition 2024; `hl-bin` is a stub that exits with code 1 |
| Formats (`hl-formats`) | BSP30, WAD3, PAK, SPR, WAV and MDL | H4: reads validated (no panic on truncated files), `Reader` with bounds checks, `tests/assets_smoke.rs`. MDL covers studio v10 (bones, sequences, textures with palette, body parts, triangle command streams, attachments) and `IDSQ` sequence groups. DEM pending |
| Maths (`hl-math`) | base ported | H5: `Vec3`, operators, `angle_vectors`/`_transpose`, `angle_matrix`/`_imatrix` (transposes of each other, as in the original), `vector_transform`, `normalize_angles`, `interpolate_angles`, `angle_between_vectors`, `vector_angles`, `vector_matrix`, `anglemod`, `q_log2`. 14 tests |
| Physics (`hl-physics`) | complete player step | H5: `MoveVars` (HL defaults), `check_velocity`, `clip_velocity`, friction, gravity variants, `prevent_mega_bunny_jumping`, `spline_fraction`, `calc_roll`, `drop_punch_angle`, `TraceWorld` and `PM_FlyMove`; `hull` (`PM_HullPointContents`, `PM_RecursiveHullCheck`, box hull); `walk` (`PM_WalkMove` with stair step); `bsp` (hull 0 from nodes, hulls 1–3 from clip nodes, `BspWorld`); `water` (`PM_InWater`, `PM_CheckWater`, `PM_WaterMove`); `collision` (`CollisionWorld`, `PhysEntity`, rotated brush hulls, ignore list, trace flags, `PM_TestPlayerPosition`); `ladder` (`PM_Ladder`, `PM_LadderMove`); `duck` (`PM_Duck`, `PM_UnDuck`, timer, spline, stuck fix); `position` (`PM_CatagorizePosition`); `player_move` (ordered `PM_PlayerMove`, water jump, jump). 83 tests, 8 of them on 125 real maps. `PM_CheckStuck`, studio hitboxes, `SOLID_CUSTOM`, step sounds and triggers stay outside the crate |
| Network (`hl-net`) | empty | H11 |
| Game (`hl-game`) | empty | H7 |
| Engine (`hl-engine`) | empty | H6 |
| Render (`hl-render`) | empty | H8 |
| FFI (`hl-ffi`) | empty | removed in H9 |
| Parity | 5 passed, 4 failed, 0 blocked | `parity/run_parity.sh` replays the oracle usercmds and exits 1 while any scenario fails or is blocked; `traces/reference/` holds the oracle traces, `traces/goldrust/` the Rust ones |

## Verified environment

- Windows 11 Pro x64 + WSL2 Arch Linux (root).
- Rust stable **1.100.1** (Windows MSVC x64 and WSL Arch, via
  `rust-toolchain.toml`).
- `just` 1.59.0, `cargo-nextest`, `cargo-deny` (0.19) and `cargo-audit`
  installed.
- `cargo check --workspace`, `clippy -D warnings`, `cargo fmt --check`,
  `cargo nextest run --no-tests=pass` (82 tests with the local assets),
  `cargo deny check` and `cargo audit` all pass.
- MSVC Build Tools 2022 in `C:\BuildTools` (MSVC 14.4, Windows SDK 10.0.26100,
  x86 and x64 tools). `scripts/build-reference-x86.ps1` builds the 32-bit
  reference tree; SDL2 2.30.9 development files are in `build/sdl2/`
  (git-ignored, downloaded from libsdl.org).
- Local assets in `assets/` (538 MB, 4325 files, SHA256 manifest in
  `docs/assets-manifest.txt`); path declared in `config.local.toml` (ignored).
- Vendor commits pinned in `docs/vendor-pins.md`.

## Technical debt and known warnings

- `just check` cannot pass yet: the parity suite (`parity/run_parity.sh`)
  fails while every scenario is `blocked`, because no oracle trace exists. The
  other gates are green.
- The reference x86 build has no per-tick `pmove` capture. `xash3d.exe` is a
  GUI-subsystem binary, so a stdin pipe cannot drive its console. The capture
  method (patch from `patches/` or usercmd replay) needs a decision first.
- `cargo-criterion`, `cargo-fuzz`, `cargo-llvm-cov`, `cargo-flamegraph`,
  `cargo-udeps`, `cbindgen` and `bindgen-cli` are not installed; add them when
  the matching milestone needs them.
- The MSVC x86 engine build needs `--enable-soft` because disabling every
  renderer leaves `ref_common.c` with a zero-length name array (C2466).
- Untriaged Phase 1 warnings: `SV_LoadProgs: couldn't get physics API`,
  missing `HUD_GetRenderInterface` exports, `hud.txt (257 should be 247)`.
- The `rust/` directory from Phase 1 is obsolete: the workspace lives at the
  root (`crates/`). See ADR-009.
- No CI pipeline: gates run locally through hooks and `just`.

## Format findings (H4, verified with the assets)

- **Sprite v2**: the on-disk `boundingradius` is a `float` (45.254833 in
  `glow01.spr`, 11.313708 in `bubble.spr`), although Xash3D declares it as
  `int32_t`. The v2 header has **no** `beamlength` (40 bytes); v1 does
  (36 bytes).
- **BSP**: some embedded textures have zero mip offsets; the engine regenerates
  those levels. `Bsp::mip_pixels` returns `Ok(None)` in that case.
- **BSP entities**: `c1a3d.bsp` contains Latin-1 bytes that are not UTF-8.
  The lump is exposed raw (`entities_bytes`) and as lossy text (`entities`).
- **WAD3**: `halflife.wad` contains 320×160 textures (`C2A1_W1`), so the limit
  is not 256×256; the parser checks that the four mips fit in the lump.
- **WAV**: `fmt `, `data` and `cue ` are read; GoldSrc loops use the first
  two `cue ` points as start and end.
- **MDL**: every table offset is relative to the start of the file. A skin
  texture at `texture.index` is raw `width * height` pixels followed by a
  768-byte palette; the file has no mip levels. Mesh triangle data is a stream
  of triangle strips (positive count) and fans (negative count) ending in a
  zero, while `numtris` counts triangles. `model.NN.mdl` files carry the
  `IDSQ` signature and a 76-byte header, not geometry. `doctor.mdl` is studio
  version 9 and Xash3D rejects it, so the parser does too. Some retail body
  part variants are empty, and the asset test allows them.

## Next step

H2: add brush-model hulls to the Rust collision world so the four failing
scenarios can match. The reference shows the cause: on `c1a0` the player meets
a moving door brush in the spawn corridor at tick 8 and is pushed up and back;
Rust walks through it. After that, add the clean reference config (ADR-008),
an MSVC x86 capture, and map spots for water and ladder scenarios.
Five of nine scenarios now match the oracle; the other four fail on a known
gap, not on tolerance.
