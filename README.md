# goldrust

A Rust reimplementation of the GoldSrc engine and the Half-Life 1 game logic,
checked tick by tick against the original game.

The playable reference is a C/C++ build of [Xash3D FWGS] and [hlsdk-portable].
The Rust code replaces it module by module. A module is accepted only when it
reproduces the behaviour of the original, which is measured with recorded
traces (see [`parity/`](parity/README.md)).

[Xash3D FWGS]: https://github.com/FWGS/xash3d-fwgs
[hlsdk-portable]: https://github.com/FWGS/hlsdk-portable

## Principles

- **Parity first.** Gameplay mechanics are frozen. Only real bugs (crashes,
  undefined behaviour, overflows) are fixed, and optimisation must not change
  observable output.
- **Your own assets.** The game data is never distributed. Point the tools at
  your own Half-Life installation.
- **Reproducible.** Every claim of parity comes from a trace that anyone can
  regenerate.

## Status

| Area | State |
|---|---|
| C/C++ reference build | Playable on Linux x86_64; MSVC x86 build available |
| File formats (`hl-formats`) | BSP v30, WAD3, PAK, SPR, WAV, MDL, entity lump; DEM header/directory and Xash3D records |
| Player movement (`hl-physics`) | Full `pm_shared` step with brush entities; 11 of 11 oracle scenarios match |
| Engine (`hl-engine`) | Installation discovery, VFS, map load, collision world |
| Game (`hl-game`) | Entity table, player spawn, headless movement loop; sliding brush doors, `trigger_auto`, `multi_manager` |
| Tools (`hl-bin`) | `info`, `map`, `trace`, `simulate` |
| Renderer | Not started |

The Rust code loads a map and moves a player headless, but it does not render,
play sound or run game rules: the only playable build is still the C/C++
reference. [`WORKSPACE.md`](WORKSPACE.md) lists exactly what is implemented,
verified, partial or blocked.

## Layout

```text
crates/     Rust workspace (formats, math, physics, engine, game, render, net, ffi, bin)
parity/     scenarios and the parity runner
traces/     reference and Rust traces (format in traces/FORMAT.md)
patches/    project patches applied to copies of the vendored sources
scripts/    environment, build and oracle scripts
vendor/     third-party sources (submodules, read-only)
docs/       decisions (ADRs), phase reports, progress
```

`assets/` (your game data) and `analysis/` (local reverse-engineering output)
are git-ignored.

## Getting started

Requirements: Rust (stable), `just`, Python 3, and a legitimate copy of
Half-Life (Steam AppID 70). The C/C++ reference build also needs a Linux or
WSL environment; see [`docs/fase1.md`](docs/fase1.md).

```bash
git clone --recursive <repository-url>
export HL_ASSETS_DIR=/path/to/your/half-life    # folder that contains valve/

just env      # check the toolchain and the assets
just test     # Rust tests (asset-dependent tests are skipped without assets)
just parity   # compare the Rust physics with the recorded oracle traces
```

To capture new oracle traces and to check the capture pipeline without any
game data, see [`parity/README.md`](parity/README.md).

## Contributing

Branch, commit and test rules are in [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Legal

The original maps, models, sounds, textures and binaries belong to Valve and
are not part of this repository. Licences of the vendored components and open
legal questions are listed in [`LICENSES.md`](LICENSES.md).
