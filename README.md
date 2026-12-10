# goldrust — Half-Life (GoldSrc) to Rust, aiming at verified parity

An incremental Rust reimplementation of the Half-Life 1 (GoldSrc) engine and
game logic. The open-source base is **Xash3D FWGS** + **hlsdk-portable**. The
behavioural oracle is the user's own **Steam Half-Life** installation.

> Golden rule: no gameplay mechanic changes. Only real bugs are fixed, and
> optimisation must not change observable output. See
> [`docs/decisiones.md`](docs/decisiones.md).

**Project governance:** rules and agent behaviour in [`AGENTS.md`](AGENTS.md);
technical context and state in [`WORKSPACE.md`](WORKSPACE.md); process,
branches and quality gates in [`WORKFLOW.md`](WORKFLOW.md); live progress in
[`docs/progreso.md`](docs/progreso.md).

## Status

| Phase | Description | State |
|------|-------------|--------|
| H0 | Structure, governance and environment | **done** (tag `checkpoint/h0-estructura-inicial`) |
| H1 | Playable C/C++ reference base | **done** on x86_64 and with MSVC x86 (`scripts/build-reference-x86.ps1`) |
| H2 | Oracle baseline (traces) | **in progress**: scripted server-side capture works; 5 of 9 scenarios pass within 0.01 on `c1a0` (`stand_still`, `jump`, `land`, `strafe`, `crouch`), 4 fail on brush-model collision |
| H3 | Difference catalogue | pending (first differences: sub-1e-6 lateral velocity drift while walking) |
| H4 | `hl-formats` in Rust | **in progress** (BSP30, WAD3, PAK, SPR, WAV, MDL; DEM pending) |
| H5 | `hl-math` + `hl-physics` in Rust | **implemented, parity partially verified**: full player step, ladders, duck; 5 of 9 oracle scenarios match within 0.01, the other 4 meet a brush-model entity the Rust collision world does not contain |
| H6–H9 | Incremental migration to Rust | pending |
| H10 | Bugs and optimisation | pending |
| H11 | Multiplayer (optional) | pending |

The Rust workspace compiles and its tests pass, but it is not yet in the
runtime path. The only playable system is the C/C++ reference build.
[`WORKSPACE.md`](WORKSPACE.md) states exactly what is implemented, verified,
partial or blocked.

## Structure

```text
goldrust/
  AGENTS.md    # permanent rules for agents
  WORKSPACE.md # technical context, state and migration strategy
  WORKFLOW.md  # process and quality gates
  Cargo.toml   # Rust workspace (repository root)
  crates/      # hl-formats, hl-math, hl-physics, hl-net, hl-game,
               # hl-engine, hl-render, hl-ffi, hl-bin
  vendor/      # third-party repositories (submodules, read-only)
  assets/      # user's local valve/ copy      (git-ignored)
  analysis/    # REA/Ghidra output             (git-ignored)
  traces/      # v1 traces (versioned); raw oracle captures (ignored)
  parity/      # parity harness and scenarios
  scripts/     # environment, asset and build scripts
  patches/     # project patches over vendor/
  docs/        # phase reports, ADRs, progress, vendor pins
  rust/        # obsolete Phase 1 skeleton (see ADR-009)
```

## Requirements (current environment: Windows 11 + WSL2 Arch Linux)

- Windows 11 x64, WSL2 with the `archlinux` distribution (Linux build).
- MSVC Build Tools 2022 x86 in `C:\BuildTools` (Windows parity build).
- Rust stable 1.100.1 on Windows MSVC x64; `just` 1.59.
- Python 3, Node.js, Java 21, CMake, Ninja (analysis and reference build).
- Half-Life AppID 70, bought and installed by the user in Steam.

Full environment notes are in [`docs/fase1.md`](docs/fase1.md) and
[`AGENTS.md`](AGENTS.md).

## Getting started

```bash
# 1. Sync submodules and record commits
just fetch

# 2. Check environment and assets (HL_ASSETS_DIR or config.local.toml)
just env

# 3. Build the Rust workspace
cargo check --workspace

# 4. C/C++ reference build (needs WSL/Linux)
just build-ref
```

## Legal notice

The original assets, maps, models, sounds and binaries belong to Valve and are
**not distributed with this repository**. Every user must supply their own
legitimate copy. See [`LICENSES.md`](LICENSES.md).
