# Project progress

Updated: 2026-12-09.

This file is the live project state. Update it at the end of every session
(see `WORKFLOW.md` §7). For the process, rules and full milestones, read
`AGENTS.md`, `WORKSPACE.md` and `WORKFLOW.md`.

## Milestones

| Milestone | State | Evidence |
|---|---|---|
| H0. Structure, governance and environment | **closed** | `AGENTS.md`, `WORKSPACE.md`, `WORKFLOW.md`, 9-crate workspace, `justfile`, hooks, `scripts/check-env.sh`. Tag `checkpoint/h0-estructura-inicial` on `a7c6528`; later fix in `a6ac6d7` |
| H1. Playable C/C++ base | **done (x86_64)**; MSVC x86 pending | `docs/fase1.md`: Xash3D + hlsdk-portable load `c1a0`, movement, shooting, save/load |
| H2. Oracle baseline | pending | — |
| H3. Catalogued differences | pending | — |
| H4. `hl-formats` | **in progress** | BSP v30, WAD3, PAK, SPR (v1/v2), WAV and MDL (studio v10 plus `IDSQ` groups) with unit tests and validation over 125 maps, 9 WADs, 384 sprites, 2,542 sounds and 323 model files in `assets/`. DEM pending |
| H5. `hl-math` + `hl-physics` | **in progress** | `hl-math` complete (14 tests); `hl-physics` has the pure `pm_shared` core, `PM_FlyMove`, hull collision, `PM_WalkMove`, a BSP hull world and water movement (38 tests, `c1a0` checked). Ladders pending |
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
| Physics (`hl-physics`) | pure core ported | H5: `MoveVars` (HL defaults), `check_velocity`, `clip_velocity`, `friction`, `accelerate`, `air_accelerate`, gravity (full/correct/fixup), `prevent_mega_bunny_jumping`, `spline_fraction`, `calc_roll`, `drop_punch_angle`, `TraceWorld` trait and `PM_FlyMove` with `add_to_touched`; plus `hull` (`PM_HullPointContents`, `PM_RecursiveHullCheck`, box hull) and `walk` (`PM_WalkMove` with stair step); `BspWorld` builds hull 0 to 3 of a map model and implements `TraceWorld`. 32 tests, including `c1a0`: the four hulls build and the spawn origin stands on a floor; `water` ports `PM_InWater`, `PM_CheckWater` and `PM_WaterMove` (6 tests). Ladders pending |
| Network (`hl-net`) | empty | H11 |
| Game (`hl-game`) | empty | H7 |
| Engine (`hl-engine`) | empty | H6 |
| Render (`hl-render`) | empty | H8 |
| FFI (`hl-ffi`) | empty | removed in H9 |
| Parity | not implemented | `parity/run_parity.sh` fails on purpose |

## Verified environment

- Windows 11 Pro x64 + WSL2 Arch Linux (root).
- Rust stable **1.100.1** (Windows MSVC x64 and WSL Arch, via
  `rust-toolchain.toml`).
- `just` 1.59.0, `cargo-nextest`, `cargo-deny` (0.19) and `cargo-audit`
  installed.
- `cargo check --workspace`, `clippy -D warnings`, `cargo fmt --check`,
  `cargo nextest run --no-tests=pass` (84 tests), `cargo deny check` and
  `cargo audit` all pass.
- MSVC Build Tools 2022 (x86 parity build planned).
- Local assets in `assets/` (538 MB, 4325 files, SHA256 manifest in
  `docs/assets-manifest.txt`); path declared in `config.local.toml` (ignored).
- Vendor commits pinned in `docs/vendor-pins.md`.

## Technical debt and known warnings

- `just check` cannot pass yet: the parity suite (`parity/run_parity.sh`)
  fails on purpose until H2/H3. The other gates are green.
- `cargo-criterion`, `cargo-fuzz`, `cargo-llvm-cov`, `cargo-flamegraph`,
  `cargo-udeps`, `cbindgen` and `bindgen-cli` are not installed; add them when
  the matching milestone needs them.
- No MSVC x86 build of Xash3D + hlsdk yet; the Phase 1 build is Linux x86_64.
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

H5: `PM_LadderMove` on the BSP hull world. Then the DEM parser.
Numeric physics parity stays blocked on the oracle baseline (H2), which needs
the MSVC x86 build and deterministic traces from the original.
