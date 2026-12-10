# Project progress

Updated: 2026-12-10.

This file is the live project state. Update it at the end of every session.
For the technical context read `WORKSPACE.md`; for branch, commit and check
rules read `CONTRIBUTING.md`.

## Milestones

| Milestone | State | Evidence |
|---|---|---|
| H0. Structure, governance and environment | **closed** | `WORKSPACE.md`, 9-crate workspace, `justfile`, hooks, `scripts/check-env.sh`. Tag `checkpoint/h0-estructura-inicial` on `a7c6528`; later fix in `a6ac6d7` |
| H1. Playable C/C++ base | **done (x86_64 and MSVC x86)** | `docs/fase1.md` for x86_64; `scripts/build-reference-x86.ps1` builds `hl.dll`, `client.dll`, `xash3d.exe`, `xash.dll`, `xash_ded.dll` (PE32 i386) on Windows |
| H2. Oracle baseline | **done**: 9 genuine captures, 9 pass | `parity/run_parity.sh` on 2026-12-10: 9 passed, 0 failed, 0 blocked. Every scenario runs in the open c1a0 deathmatch area with an explicit `spawn` and `yaw`, and `touched` records the model name of each entity, so no edict number or moving door can make the comparison depend on the game layer (ADR-017) |
| H3. Catalogued differences | **in progress** | the four differences are attributed: missing door/edict identity (ADR-015) and the moving `doorbars` door near the c1a0 spawn; no tolerance was raised |
| H4. `hl-formats` | **in progress** | BSP v30, WAD3, PAK, SPR, WAV, MDL, entity lump. DEM: `HLDEMO` and `IDEM` headers, directory and the Xash3D record stream; `HLDEMO` records are documented as unparsed (ADR-016) |
| H5. `hl-math` + `hl-physics` | **verified against the oracle** | complete player step; collision world loads the map's solid brush entities (`CollisionWorld::from_map`); 2026-12-10 parity 9/9 |
| H6. `hl-engine` | **in progress** | installation discovery, VFS (loose then PAK), BSP map load, entity list, collision world, frame clock, console variables and commands. No window, sound or renderer |
| H7. `hl-game` | **in progress** | entity table, player spawn, one-tick movement loop on `c1a0`, sliding brush doors, `func_button`, trigger_once/multiple, trigger_hurt, trigger_push, `trigger_auto`, `multi_manager`, item pickups, integrated `Session`. No AI, weapons or save/load |
| H8. `hl-render` | pending | — |
| H9. Single 100 % Rust binary | pending | — |
| H10. Non-mechanic bugs and performance | pending | — |
| H11. Multiplayer (optional) | pending | — |

## State by component

| Component | State | Notes |
|---|---|---|
| Rust workspace | builds (`cargo check --workspace`) | 9 crates; edition 2024; `hl-bin` runs `info`, `map`, `trace` and `simulate` |
| Formats (`hl-formats`) | BSP30, WAD3, PAK, SPR, WAV and MDL | H4: reads validated (no panic on truncated files), `Reader` with bounds checks, `tests/assets_smoke.rs`. MDL covers studio v10 (bones, sequences, textures with palette, body parts, triangle command streams, attachments) and `IDSQ` sequence groups. DEM pending |
| Maths (`hl-math`) | base ported | H5: `Vec3`, operators, `angle_vectors`/`_transpose`, `angle_matrix`/`_imatrix` (transposes of each other, as in the original), `vector_transform`, `normalize_angles`, `interpolate_angles`, `angle_between_vectors`, `vector_angles`, `vector_matrix`, `anglemod`, `q_log2`. 14 tests |
| Physics (`hl-physics`) | complete player step | H5: `MoveVars` (HL defaults), `check_velocity`, `clip_velocity`, friction, gravity variants, `prevent_mega_bunny_jumping`, `spline_fraction`, `calc_roll`, `drop_punch_angle`, `TraceWorld` and `PM_FlyMove`; `hull` (`PM_HullPointContents`, `PM_RecursiveHullCheck`, box hull); `walk` (`PM_WalkMove` with stair step); `bsp` (hull 0 from nodes, hulls 1–3 from clip nodes, `BspWorld`); `water` (`PM_InWater`, `PM_CheckWater`, `PM_WaterMove`); `collision` (`CollisionWorld`, `PhysEntity`, rotated brush hulls, ignore list, trace flags, `PM_TestPlayerPosition`); `ladder` (`PM_Ladder`, `PM_LadderMove`); `duck` (`PM_Duck`, `PM_UnDuck`, timer, spline, stuck fix); `position` (`PM_CatagorizePosition`); `player_move` (ordered `PM_PlayerMove`, water jump, jump). 83 tests, 8 of them on 125 real maps. `PM_CheckStuck`, studio hitboxes, `SOLID_CUSTOM`, step sounds and triggers stay outside the crate |
| Network (`hl-net`) | empty | H11 |
| Game (`hl-game`) | sliding brush doors (`func_door`), `trigger_auto`, `multi_manager`; entity table, player, one tick of movement | H7 |
| Engine (`hl-engine`) | empty | H6 |
| Render (`hl-render`) | empty | H8 |
| FFI (`hl-ffi`) | empty | removed in H9 |
| Parity | 11 passed, 0 failed, 0 blocked | `parity/run_parity.sh` replays the oracle usercmds; `traces/reference/` holds the oracle traces, `traces/goldrust/` the Rust ones |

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

Parity: all eleven scenarios pass, including `wall`, `bhop`, `wall_sp` and
`bhop_sp`. The moving `doorbars` door is now simulated in `hl-game`.
`walk_forward` and `walk_backward` compare by model name (ADR-017).

Engine/game: add doors, triggers and entity thinking to `hl-game` (the loop is
movement only), then the renderer foundation (H8).
