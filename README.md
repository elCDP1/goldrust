# goldrust — Half-Life (GoldSrc) → Rust con paridad verificada

Proyecto de reimplementación incremental en Rust del motor y la lógica de Half-Life 1
(GoldSrc), usando como base open source **Xash3D FWGS** + **hlsdk-portable**, y como
oráculo de comportamiento el **Half-Life original de Steam** instalado por el usuario.

> Regla de oro: no se cambia ninguna mecánica del juego. Solo se corrigen bugs reales
> y se optimiza sin alterar el resultado observable. Ver `docs/decisiones.md`.

## Estado

| Fase | Descripción | Estado |
|------|-------------|--------|
| 1 | Entorno reproducible + base jugable | **completada** (x86_64; ver `docs/fase1.md`) |
| 2 | Línea base de referencia (oráculo) | pendiente |
| 3 | Harness de paridad y ajuste | pendiente |
| 4 | Migración incremental a Rust | pendiente |
| 5 | Bugs y optimización | pendiente |

## Estructura

```
goldrust/
  vendor/      # repos de terceros (submódulos, sin modificar)
  assets/      # copia local de valve/ del usuario  (IGNORADO por git)
  analysis/    # salidas de REA/Ghidra              (IGNORADO por git)
  traces/      # trazas de referencia (CSV/JSON versionables; demos no)
  parity/      # harness y tests de paridad
  rust/        # workspace Cargo del proyecto nuevo
  scripts/     # bootstrap de entorno, assets, builds
  patches/     # parches nuestros sobre vendor/
  docs/        # informes por fase, decisiones, LICENSES.md
```

## Requisitos (entorno actual: Windows 11 + WSL2 Arch Linux)

- Windows 11 x64, WSL2 con la distro `archlinux` (build Linux).
- MSVC Build Tools 2022 x86 en `C:\BuildTools` (build Windows de referencia).
- Rust stable (host + target i686), Python 3, Node.js, CMake, Ninja.
- Half-Life AppID 70 comprado e instalado por el usuario en Steam.
  Ruta detectada: `C:\Program Files (x86)\Steam\steamapps\common\Half-Life`.

Guía completa en `docs/fase1.md`.

## Puesta en marcha

```powershell
# 1. Sincronizar submódulos (vendor/)
git submodule update --init --recursive

# 2. Preparar assets locales (copia, nunca en git)
powershell -ExecutionPolicy Bypass -File scripts/prepare-assets.ps1

# 3. Compilar (dentro de WSL)
wsl -d archlinux -- bash scripts/build-all.sh
```

## Aviso legal

Los assets, mapas, modelos, sonidos y binarios originales son propiedad de Valve y
**no se distribuyen con este repositorio**. Cada usuario debe aportar su propia copia
legítima. Ver `LICENSES.md`.
