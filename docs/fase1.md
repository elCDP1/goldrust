# Fase 1 — Entorno reproducible y base jugable

**Estado: completada** (2026-12-09), con las salvedades indicadas en §8.
Objetivo: Half-Life jugable sobre Xash3D FWGS + hlsdk-portable, con los assets
legítimos del usuario, y todo reproducible.

## 1. Entorno

| Elemento | Valor |
|---|---|
| SO host | Windows 11 Pro 10.0.26300, x64, 16 hilos |
| Build Linux | WSL2, distro `archlinux`, kernel 6.18.58.1, 7.6 GiB RAM |
| Disco | `C:` 48.5 GB libres; VHDX WSL 928 GB libres |
| MSVC | Build Tools 2022 (`C:\BuildTools`, VC Tools x86/x64) |
| Rust | 1.98 (Windows) / 1.99 (WSL) |
| Node | 24.13 (Windows) / 26.13 (WSL) |
| Java | 21 (WSL, para Ghidra) / 8 (Windows, insuficiente para Ghidra) |
| CMake | 4.5.1 (Windows) / `cmake` Arch (WSL) |
| GCC / Clang | GCC 16.2.1 / clang 22 (WSL) |
| Half-Life | Steam AppID 70, `PatchVersion=1.1.2.2` (25th Anniversary) |
| Ruta HL | `C:\Program Files (x86)\Steam\steamapps\common\Half-Life` |
| Assets | copiados a `assets/valve` (538.1 MB, 4325 ficheros) |

### Adaptaciones respecto al prompt original

El prompt asume Ubuntu/Debian. En este equipo:

- Ubuntu → **Arch Linux en WSL2**. Traducción de paquetes: `apt` → `pacman`
  (`sdl2`, `freetype2`, `fontconfig`, `opus`, `bzip2`, `cmake`, `ninja`, `clang`,
  `valgrind`, `jdk21-openjdk`, `xorg-server-xvfb`, `xdotool`, `imagemagick`).
- El proyecto vive en la raíz del repo `goldrust`, no en `~/hl-rust`.
- **32 bits (i686) Linux no es viable en Arch**: `multilib` no incluye
  `lib32-sdl2` ni `lib32-mpg123`. El build de paridad x86 se hará con **MSVC x86**
  en Windows (mismo compilador que el oráculo `hl.exe`); ver ADR-004/007.
- `-basedir` no existe en Xash3D FWGS: el directorio base se pasa por
  `XASH3D_BASEDIR` (documentado en los scripts).

## 2. Repos vendor (commits fijados)

Submódulos en `vendor/`, con `ignore = all` para no ensuciar el repo con builds.

| Repo | Commit | Rama | Licencia |
|---|---|---|---|
| xash3d-fwgs | `6889d58563b8c53ba141bcfc83eac42f778b438a` | master | GPL-3.0 |
| hlsdk-portable | `b562490665c48d273f352d62228577cd003c4d92` | master | HL SDK (Valve) |
| halflife | `b1b5cf5892918535619b2937bb927e46cb097ba1` | master | HL SDK (Valve) |
| ReHLDS | `8305936010ccd038af7665a17527df5c53965f58` | master | GPL-3.0 |

Los clonados se hicieron con `git submodule add` + `git submodule update --init
--recursive` (nunca ZIP de GitHub). Los submódulos internos de xash3d-fwgs se
trajeron con `--depth 1`; los cuatro repos principales son clones completos.

## 3. Build

### Motor — Xash3D FWGS (Linux x86_64, release)

```bash
./waf configure -T release -8 --enable-dedicated
./waf build -j16
./waf install --destdir=build/xash3d-stage
```

Resultado: **OK en 4m05s**. Artefactos:

| Fichero | Tamaño |
|---|---|
| `xash3d` | 27 KB |
| `libxash.so` | 12 MB |
| `libxash_ded.so` | — (dedicado) |
| `filesystem_stdio.so` | 474 KB |
| `libref_gl.so` | 1.7 MB |
| `libmenu.so` | 6.9 MB |
| `valve/extras.pk3` | 152 ficheros |

Versión reportada por el motor: **Xash3D FWGS 49/0.21 (linux-amd64 build 4269)**.

### Juego — hlsdk-portable (Linux x86_64, release)

```bash
./waf configure -T release -8
./waf build -j16
./waf install --destdir=build/hlsdk-stage
```

Resultado: **OK en 55s**. Artefactos copiados a `assets/valve`:

| Fichero | Tamaño | Destino |
|---|---|---|
| `hl_amd64.so` | 10.98 MB | `assets/valve/dlls/` |
| `client_amd64.so` | 5.86 MB | `assets/valve/cl_dlls/` |

Opciones de compilación relevantes de hlsdk-portable (salida de `waf configure`):
predicción local de armas **ON**, `SPEAKABLE_TARGETS` **ON**, `hud_allow_hd` **ON**,
satchel antiguo **OFF**. Estas opciones pueden diferir de HL25 y se revisarán en
Fase 2 (catálogo de diferencias).

### Assets

- Copia local de `valve/` con `robocopy`; **Steam no se modifica**.
- Manifiesto de hashes en `docs/assets-manifest.txt` (4325 ficheros + binarios
  clave `hl.exe`, `hw.dll`, `sw.dll`, `valve/dlls/hl.dll`,
  `valve/cl_dlls/client.dll`, `valve/steam.inf`).
- `assets/` está en `.gitignore`; no se versiona ningún asset.

## 4. Verificación funcional

### 4.1 Servidor dedicado (`scripts/smoke-dedicated.sh`)

```
map c1a0
4 player server started
level loaded at 10.22 sec
version : 49/0.21 4269 insecure (70)
map     : c1a0
```

El grafo del mapa, entidades, modelos y sonidos cargan sin errores críticos.
`save`/`load` no existen en el servidor dedicado (son comandos de cliente), por
lo que la persistencia se verificó en el cliente (§4.2).

### 4.2 Cliente en Xvfb (`scripts/smoke-client-xvfb.sh`, `scripts/smoke-input.sh`)

Ejecución headless con Xvfb + llvmpipe, entrada inyectada con `xdotool` y capturas
con ImageMagick. Salidas en `analysis/smoke-client/` y `analysis/smoke-input/`
(**no versionadas**: contienen imágenes del juego).

| Comprobación | Evidencia |
|---|---|
| Carga de `c1a0` | captura con la intro del tranvía renderizada |
| Movimiento | `cl_showpos`: `pos 984.00 654.00` → `908.09 1023.97` tras caminar |
| Guardar | `Saving game to save/autotest.sav...` + `SAVE/autotest.sav` (85 KB) + `.bmp` |
| Cargar | `Loading game from save/autotest.sav...` + `Loading game from save/c1a0.HL1` |
| HUD / armas | HUD completo, lista de armas y viewmodel tras `impulse 101` |
| Disparo | pistola `18` → `15` balas tras 3 clicks y decal de impacto en la pared |

Conclusión: **el criterio de éxito de Fase 1 se cumple** (arranque, `c1a0`,
movimiento, disparo, guardar/cargar), sobre build x86_64 Linux.

## 5. Reproducibilidad

```powershell
git clone --recursive https://github.com/elCDP1/goldrust
cd goldrust
powershell -ExecutionPolicy Bypass -File scripts/prepare-assets.ps1
wsl -d archlinux -- bash scripts/setup-wsl.sh
wsl -d archlinux -- bash scripts/build-all.sh
scripts\play.bat +map c1a0
```

## 6. Advertencias conocidas (no bloqueantes)

- `SV_LoadProgs: couldn't get physics API`: el GameDLL no exporta la API de física
  extendida de Xash3D. El juego funciona con la ruta GoldSrc; **pendiente** de
  confirmar en Fase 2 si afecta a la paridad de movimiento.
- `CL_LoadProgs: failed to get address of HUD_GetRenderInterface / HUD_ClipMoveToEntity /
  IN_ClientTouchEvent / HUD_GetSoundInterface / Voice_StartChannel`: extensiones
  opcionales de Xash3D que hlsdk-portable master no exporta; HUD y voces funcionan
  por la interfaz legacy.
- `unexpected end of sprites/hud.txt (257 should be 247)`: diferencia de longitud
  del `hud.txt` de Steam respecto al esperado; el HUD se dibuja correctamente.
- `FS_LoadImage: couldn't load "gfx/shell/..."`: imágenes del menú que no están en
  los assets de Steam; Xash3D usa `extras.pk3`. Cosmético del menú.
- `Unknown command "s_refgain"`, `"gl_texturemode"`, etc.: cvars de GoldSrc que
  Xash3D no implementa. Se revisarán como diferencias en Fase 2.

## 7. Cambios y decisiones

- ADR-001 (plataforma Windows/WSL2), ADR-002 (submódulos), ADR-003 (copia de
  assets), ADR-004/007 (x86_64 primero; x86 vía MSVC), ADR-005 (raíz del repo),
  ADR-006 (trazas) en `docs/decisiones.md`.
- Scripts: `build-xash3d.sh`, `build-all.sh`, `setup-wsl.sh`, `prepare-assets.ps1`,
  `run-game.sh`, `play.bat`, `smoke-dedicated.sh`, `smoke-client-xvfb.sh`,
  `smoke-input.sh`.

## 8. Pendiente / riesgos

1. **Build x86 de paridad**: falta compilar Xash3D + hlsdk con MSVC x86 en Windows
   (o una distro Ubuntu WSL con multiarch) y comparar FP con el original.
   Es el trabajo central de Fase 2/3; no bloquea Fase 1.
2. **Assets del usuario**: la copia incluye `config.cfg` y `SAVE/` personales del
   usuario. Para tests deterministas habrá que usar una config limpia
   (`-nowriteconfig`, configs de referencia) en Fase 2.
3. **Rutas**: `assets/` ocupa 538 MB; `build/` y `analysis/` están ignorados.
4. **Versión del SDK**: master de hlsdk-portable aplica bugfixes que el HL 1.1.2.2
   original puede no tener. En Fase 2 se catalogará cada diferencia
   (BUG/MECÁNICA) antes de tocar nada.
