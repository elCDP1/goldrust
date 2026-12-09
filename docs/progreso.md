# Progreso del proyecto

Actualizado: 2026-12-09.

Este archivo es el estado vivo del proyecto. Se actualiza al cerrar cada sesión
(ver `WORKFLOW.md` §3.6). Para el proceso, reglas y hitos completos, consultar
`AGENTS.md` y `WORKFLOW.md`.

## Hitos

| Hito | Estado | Evidencia |
|---|---|---|
| H0. Estructura, gobierno y entorno | **cerrado** | `AGENTS.md`, `WORKFLOW.md`, workspace de 9 crates, `justfile`, hooks, `scripts/check-env.sh`. Tag `checkpoint/h0-estructura-inicial` en `a7c6528`; corrección posterior en `a6ac6d7` |
| H1. Base C/C++ jugable | **hecho (x86_64)**; MSVC x86 pendiente | `docs/fase1.md`: Xash3D + hlsdk-portable arrancan `c1a0`, movimiento, disparo, guardado/carga |
| H2. Línea base del oráculo | pendiente | — |
| H3. Diferencias catalogadas | pendiente | — |
| H4. `hl-formats` | **en curso** | BSP v30, WAD3, PAK, SPR (v1/v2) y WAV con tests unitarios y verificación sobre los 125 mapas, 9 WAD, 384 sprites y 2542 sonidos de `assets/`. Faltan MDL y DEM |
| H5. `hl-math` + `hl-physics` | **en curso** | `hl-math` cerrado (14 tests) y núcleo puro de `pm_shared` (20 tests), incluido `PM_FlyMove`; falta `PM_WalkMove`, escaleras y agua |
| H6. `hl-engine` | pendiente | — |
| H7. `hl-game` | pendiente | — |
| H8. `hl-render` | pendiente | — |
| H9. Binario único 100 % Rust | pendiente | — |
| H10. Bugs no mecánicos y rendimiento | pendiente | — |
| H11. Multijugador (opcional) | pendiente | — |

## Estado por componente

| Componente | Estado | Notas |
|---|---|---|
| Workspace Rust | compila (`cargo check --workspace`) | 9 crates vacíos; edición 2024; `hl-bin` es un stub que sale con código 1 |
| Formatos (`hl-formats`) | BSP30, WAD3, PAK, SPR y WAV | H4: lectura validada (nunca pánico con ficheros truncados), `Reader` con límites y `tests/assets_smoke.rs`. Falta MDL y DEM |
| Matemáticas (`hl-math`) | base portada | H5: `Vec3`, operadores, `angle_vectors`/`_transpose`, `angle_matrix`/`_imatrix` (transpuestas entre sí, como el original), `vector_transform`, `normalize_angles`, `interpolate_angles`, `angle_between_vectors`, `vector_angles`, `vector_matrix`, `anglemod`, `q_log2`. 14 tests |
| Física (`hl-physics`) | núcleo puro portado | H5: `MoveVars` HL, `check_velocity`, `clip_velocity`, `friction`, `accelerate`, `air_accelerate`, gravedad (completa/correcta/fixup), `prevent_mega_bunny_jumping`, `spline_fraction`, `calc_roll`, `drop_punch_angle`, trait `TraceWorld` y `PM_FlyMove` con `add_to_touched`. 20 tests. Falta `PM_WalkMove`, escaleras y agua |
| Red (`hl-net`) | vacío | H11 |
| Juego (`hl-game`) | vacío | H7 |
| Motor (`hl-engine`) | vacío | H6 |
| Render (`hl-render`) | vacío | H8 |
| FFI (`hl-ffi`) | vacío | se elimina en H9 |
| Paridad | no implementada | `parity/run_parity.sh` falla a propósito |

## Entorno verificado

- Windows 11 Pro x64 + WSL2 Arch Linux (root).
- Rust stable **1.100.1** (Windows MSVC x64) y **1.100.1** (WSL Arch, actualizado
  por `rust-toolchain.toml`).
- `just` 1.59.0, `cargo-nextest`, `cargo-deny` (0.19) y `cargo-audit` instalados.
- `cargo check --workspace`, `clippy -D warnings`, `cargo fmt --check`,
  `cargo nextest run --no-tests=pass`, `cargo deny check` y `cargo audit` en verde.
- MSVC Build Tools 2022 (build de paridad x86 planificado).
- Assets locales en `assets/` (538 MB, 4325 archivos, manifiesto SHA256 en
  `docs/assets-manifest.txt`); ruta declarada en `config.local.toml` (ignorado).
- Vendor fijado en `docs/vendor-pins.md`.

## Deuda técnica y avisos conocidos

- `just check` no puede pasar en H0: la suite de paridad (`parity/run_parity.sh`)
  falla a propósito hasta H2/H3. El resto de puertas ya están en verde.
- `cargo-criterion`, `cargo-fuzz`, `cargo-llvm-cov`, `cargo-flamegraph`,
  `cargo-udeps`, `cbindgen` y `bindgen-cli` aún no están instalados; se añadirán
  cuando el hito correspondiente los necesite.
- Build MSVC x86 de Xash3D + hlsdk sin hacer; el de Fase 1 es Linux x86_64.
- Avisos de Fase 1 sin triar: `SV_LoadProgs: couldn't get physics API`, exports
  `HUD_GetRenderInterface` ausentes, `hud.txt (257 should be 247)`.
- El directorio `rust/` de Fase 1 quedó obsoleto: el workspace vive en la raíz
  (`crates/`). Ver ADR-009.

## Hallazgos de formato (H4, verificados con los assets)

- **Sprite v2**: el `boundingradius` en disco es un `float` (45.254833 en
  `glow01.spr`, 11.313708 en `bubble.spr`), aunque Xash3D lo declare `int32_t`.
  La cabecera v2 **no** tiene `beamlength` (son 40 bytes); la v1 sí (36 bytes).
- **BSP**: algunas texturas embebidas tienen desplazamientos de mip a cero; el
  motor regenera esos niveles. `Bsp::mip_pixels` devuelve `Ok(None)` en ese caso.
- **Entidades BSP**: `c1a3d.bsp` incluye bytes Latin-1 no UTF-8. El lump se
  expone en crudo (`entities_bytes`) y como texto con sustitución (`entities`).
- **WAD3**: `halflife.wad` contiene texturas de 320x160 (`C2A1_W1`), así que el
  límite no es 256x256; se valida que los cuatro mips caben en el lump.
- **WAV**: se leen `fmt `, `data` y `cue `; los bucles de GoldSrc usan los dos
  primeros puntos `cue ` como inicio y fin.

## Próximo paso

H4 (continuación): parser de MDL (studio v10: cabecera, huesos, secuencias,
bodyparts y texturas) y de DEM. Después, H5: `PM_WalkMove`, escaleras y agua.
La paridad numérica de la física queda pendiente de la línea base del oráculo
(H2), que necesita el build MSVC x86 y trazas deterministas del original.
