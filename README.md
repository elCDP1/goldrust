# goldrust — Half-Life (GoldSrc) → Rust con paridad verificada

Proyecto de reimplementación incremental en Rust del motor y la lógica de Half-Life 1
(GoldSrc), usando como base open source **Xash3D FWGS** + **hlsdk-portable**, y como
oráculo de comportamiento el **Half-Life original de Steam** instalado por el usuario.

> Regla de oro: no se cambia ninguna mecánica del juego. Solo se corrigen bugs reales
> y se optimiza sin alterar el resultado observable. Ver `docs/decisiones.md`.

**Gobierno del proyecto:** reglas y comportamiento del agente en
[`AGENTS.md`](AGENTS.md); proceso, ramas, commits y checkpoints en
[`WORKFLOW.md`](WORKFLOW.md); estado vivo en [`docs/progreso.md`](docs/progreso.md).

## Estado

| Fase | Descripción | Estado |
|------|-------------|--------|
| H0 | Estructura, gobierno y entorno | **completada** (tag `checkpoint/h0-estructura-inicial`) |
| H1 | Base de referencia C/C++ jugable | **completada en x86_64**; MSVC x86 pendiente (ver `docs/fase1.md`) |
| H2 | Línea base de referencia (oráculo) | pendiente |
| H3 | Harness de paridad y ajuste | pendiente |
| H4–H9 | Migración incremental a Rust | pendiente |
| H10 | Bugs y optimización | pendiente |
| H11 | Multijugador (opcional) | pendiente |

## Estructura

```
goldrust/
  Cargo.toml   # workspace Rust (raíz del repo)
  crates/      # hl-formats, hl-math, hl-physics, hl-net, hl-game,
               # hl-engine, hl-render, hl-ffi, hl-bin
  vendor/      # repos de terceros (submódulos, sin modificar)
  assets/      # copia local de valve/ del usuario  (IGNORADO por git)
  analysis/    # salidas de REA/Ghidra              (IGNORADO por git)
  traces/      # trazas de referencia (CSV/JSON versionables; demos no)
  parity/      # harness y tests de paridad
  scripts/     # bootstrap de entorno, assets, builds
  patches/     # parches nuestros sobre vendor/
  docs/        # informes por fase, decisiones, progreso, LICENSES.md
  rust/        # legado de Fase 1 (no se usa; ver ADR-009)
```

## Requisitos (entorno actual: Windows 11 + WSL2 Arch Linux)

- Windows 11 x64, WSL2 con la distro `archlinux` (build Linux).
- MSVC Build Tools 2022 x86 en `C:\BuildTools` (build Windows de referencia).
- Rust stable 1.100.1 en Windows MSVC x64 y 1.99 en WSL; `just` 1.59.
- Python 3, Node.js, Java 21, CMake, Ninja (análisis y build de referencia).
- Half-Life AppID 70 comprado e instalado por el usuario en Steam.

Guía completa en `docs/fase1.md`; reglas de entorno en `AGENTS.md` §4.

## Puesta en marcha

```bash
# 1. Sincronizar submódulos y anotar commits
just fetch

# 2. Comprobar entorno y assets (HL_ASSETS_DIR o config.local.toml)
just env

# 3. Compilar el workspace Rust
cargo check --workspace

# 4. Base de referencia C/C++ (requiere WSL/Linux)
just build-ref
```

## Aviso legal

Los assets, mapas, modelos, sonidos y binarios originales son propiedad de Valve y
**no se distribuyen con este repositorio**. Cada usuario debe aportar su propia copia
legítima. Ver `LICENSES.md`.
