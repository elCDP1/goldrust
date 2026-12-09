# Phase 1 — Reproducible environment and playable base

**State: complete** (2026-12-09), with the caveats listed in §8.
Goal: a playable Half-Life on Xash3D FWGS + hlsdk-portable, using the user's
legitimate assets, with a reproducible process.

## 1. Environment

| Item | Value |
|---|---|
| Host OS | Windows 11 Pro 10.0.26300, x64, 16 threads |
| Linux build | WSL2, distribution `archlinux`, kernel 6.18.58.1, 7.6 GiB RAM |
| Disk | `C:` 48.5 GB free; WSL VHDX 928 GB free |
| MSVC | Build Tools 2022 (`C:\BuildTools`, VC Tools x86/x64) |
| Rust | 1.98 (Windows) / 1.99 (WSL) at the time |
| Node | 24.13 (Windows) / 26.13 (WSL) |
| Java | 21 (WSL, for Ghidra) / 8 (Windows, too old for Ghidra) |
| CMake | 4.5.1 (Windows) / `cmake` from Arch (WSL) |
| GCC / Clang | GCC 16.2.1 / clang 22 (WSL) |
| Half-Life | Steam AppID 70, `PatchVersion=1.1.2.2` (25th Anniversary) |
| HL path | `C:\Program Files (x86)\Steam\steamapps\common\Half-Life` |
| Assets | copied to `assets/valve` (538.1 MB, 4325 files) |

### Adaptations from the original prompt

The prompt assumes Ubuntu/Debian. On this machine:

- Ubuntu → **Arch Linux in WSL2**. Package translation: `apt` → `pacman`
  (`sdl2`, `freetype2`, `fontconfig`, `opus`, `bzip2`, `cmake`, `ninja`,
  `clang`, `valgrind`, `jdk21-openjdk`, `xorg-server-xvfb`, `xdotool`,
  `imagemagick`).
- The project lives at the root of the `goldrust` repository, not in
  `~/hl-rust`.
- **32-bit (i686) Linux is not viable on Arch**: `multilib` does not include
  `lib32-sdl2` or `lib32-mpg123`. The x86 parity build uses **MSVC x86** on
  Windows (the same compiler family as the `hl.exe` oracle); see ADR-004 and
  ADR-007.
- `-basedir` does not exist in Xash3D FWGS: the base directory is passed
  through `XASH3D_BASEDIR` (documented in the scripts).

## 2. Vendor repositories (pinned commits)

Submodules in `vendor/`, with `ignore = all` so builds do not dirty the
repository.

| Repo | Commit | Branch | Licence |
|---|---|---|---|
| xash3d-fwgs | `6889d58563b8c53ba141bcfc83eac42f778b438a` | master | GPL-3.0 |
| hlsdk-portable | `b562490665c48d273f352d62228577cd003c4d92` | master | HL SDK (Valve) |
| halflife | `b1b5cf5892918535619b2937bb927e46cb097ba1` | master | HL SDK (Valve) |
| ReHLDS | `8305936010ccd038af7665a17527df5c53965f58` | master | GPL-3.0 |

Cloning used `git submodule add` + `git submodule update --init --recursive`,
never GitHub ZIP archives. Internal submodules of xash3d-fwgs were fetched with
`--depth 1`; the four main repositories are full clones.

## 3. Build

### Engine — Xash3D FWGS (Linux x86_64, release)

```bash
./waf configure -T release -8 --enable-dedicated
./waf build -j16
./waf install --destdir=build/xash3d-stage
```

Result: **OK in 4m05s**. Artefacts:

| File | Size |
|---|---|
| `xash3d` | 27 KB |
| `libxash.so` | 12 MB |
| `libxash_ded.so` | — (dedicated) |
| `filesystem_stdio.so` | 474 KB |
| `libref_gl.so` | 1.7 MB |
| `libmenu.so` | 6.9 MB |
| `valve/extras.pk3` | 152 files |

Engine version reported at start-up: **Xash3D FWGS 49/0.21
(linux-amd64 build 4269)**.

### Game — hlsdk-portable (Linux x86_64, release)

```bash
./waf configure -T release -8
./waf build -j16
./waf install --destdir=build/hlsdk-stage
```

Result: **OK in 55s**. Artefacts copied to `assets/valve`:

| File | Size | Destination |
|---|---|---|
| `hl_amd64.so` | 10.98 MB | `assets/valve/dlls/` |
| `client_amd64.so` | 5.86 MB | `assets/valve/cl_dlls/` |

Relevant hlsdk-portable build options (from `waf configure`): local weapon
prediction **ON**, `SPEAKABLE_TARGETS` **ON**, `hud_allow_hd` **ON**, legacy
satchel **OFF**. These options may differ from HL25 and will be reviewed in
Phase 2 (difference catalogue).

### Assets

- Local copy of `valve/` made with `robocopy`; **Steam is not modified**.
- Hash manifest in `docs/assets-manifest.txt` (4325 files plus the key
  binaries `hl.exe`, `hw.dll`, `sw.dll`, `valve/dlls/hl.dll`,
  `valve/cl_dlls/client.dll`, `valve/steam.inf`).
- `assets/` is in `.gitignore`; no asset is committed.

## 4. Functional verification

### 4.1 Dedicated server (`scripts/smoke-dedicated.sh`)

```
map c1a0
4 player server started
level loaded at 10.22 sec
version : 49/0.21 4269 insecure (70)
map     : c1a0
```

The map graph, entities, models and sounds load without critical errors.
`save`/`load` do not exist on a dedicated server (they are client commands),
so persistence was verified in the client (§4.2).

### 4.2 Client under Xvfb (`scripts/smoke-client-xvfb.sh`, `scripts/smoke-input.sh`)

Headless run with Xvfb + llvmpipe, input injected with `xdotool` and captures
made with ImageMagick. Output goes to `analysis/smoke-client/` and
`analysis/smoke-input/` (**not versioned**: they contain in-game images).

| Check | Evidence |
|---|---|
| `c1a0` loads | screenshot with the tram intro rendered |
| Movement | `cl_showpos`: `pos 984.00 654.00` → `908.09 1023.97` after walking |
| Save | `Saving game to save/autotest.sav...` + `SAVE/autotest.sav` (85 KB) + `.bmp` |
| Load | `Loading game from save/autotest.sav...` + `Loading game from save/c1a0.HL1` |
| HUD / weapons | full HUD, weapon list and viewmodel after `impulse 101` |
| Shooting | pistol `18` → `15` bullets after 3 clicks, impact decal on the wall |

Conclusion: **the Phase 1 success criterion is met** (start, `c1a0`, movement,
shooting, save/load) on the Linux x86_64 build.

## 5. Reproducibility

```powershell
git clone --recursive https://github.com/elCDP1/goldrust
cd goldrust
powershell -ExecutionPolicy Bypass -File scripts/prepare-assets.ps1
wsl -d archlinux -- bash scripts/setup-wsl.sh
wsl -d archlinux -- bash scripts/build-all.sh
scripts\play.bat +map c1a0
```

## 6. Known warnings (non-blocking)

- `SV_LoadProgs: couldn't get physics API`: the game DLL does not export
  Xash3D's extended physics API. The game runs on the GoldSrc path; Phase 2
  must confirm whether this affects movement parity.
- `CL_LoadProgs: failed to get address of HUD_GetRenderInterface /
  HUD_ClipMoveToEntity / IN_ClientTouchEvent / HUD_GetSoundInterface /
  Voice_StartChannel`: optional Xash3D extensions that hlsdk-portable master
  does not export. HUD and voices work through the legacy interface.
- `unexpected end of sprites/hud.txt (257 should be 247)`: the Steam `hud.txt`
  differs in length from the expected file; the HUD still draws correctly.
- `FS_LoadImage: couldn't load "gfx/shell/..."`: menu images that are not in
  the Steam assets; Xash3D uses `extras.pk3`. Cosmetic menu difference.
- `Unknown command "s_refgain"`, `"gl_texturemode"`, etc.: GoldSrc cvars that
  Xash3D does not implement. They will be reviewed as differences in Phase 2.

## 7. Changes and decisions

- ADR-001 (Windows/WSL2 platform), ADR-002 (submodules), ADR-003 (asset
  copy), ADR-004/007 (x86_64 first; x86 through MSVC), ADR-005 (repository
  root), ADR-006 (traces) in [`decisiones.md`](decisiones.md).
- Scripts: `build-xash3d.sh`, `build-all.sh`, `setup-wsl.sh`,
  `prepare-assets.ps1`, `run-game.sh`, `play.bat`, `smoke-dedicated.sh`,
  `smoke-client-xvfb.sh`, `smoke-input.sh`.

## 8. Pending work and risks

1. **x86 parity build**: Xash3D + hlsdk still need an MSVC x86 build on
   Windows (or an Ubuntu WSL distribution with multiarch) and a floating-point
   comparison with the original. This is the core of Phase 2/3 and does not
   block Phase 1.
2. **User assets**: the copy includes the user's personal `config.cfg` and
   `SAVE/` files. Deterministic tests need a clean configuration
   (`-nowriteconfig`, reference configs) in Phase 2.
3. **Disk use**: `assets/` takes 538 MB; `build/` and `analysis/` are ignored.
4. **SDK version**: hlsdk-portable master includes fixes that the original HL
   1.1.2.2 may not have. Phase 2 must classify each difference (BUG/MECHANIC)
   before changing anything.
