# Fase 1 — Entorno reproducible y base jugable

Estado: **en curso** (se completa al final de esta fase).

Este documento se rellena con datos reales (versiones, commits, resultados de build)
a medida que se ejecutan los pasos. No se inventan resultados: si algo falla, queda
anotado aquí.

## 1. Entorno detectado

| Elemento | Valor |
|---|---|
| SO | Windows 11 Pro 10.0.26300 (x64, 16 hilos) |
| Shell del agente | PowerShell 5.1 (Windows) |
| WSL | WSL2, distro `archlinux` (Arch Linux, kernel 6.18.58.1) |
| RAM WSL | 7.6 GiB |
| Disco | `C:` 48.5 GB libres; WSL VHDX 928 GB libres |
| MSVC | Build Tools 2022 en `C:\BuildTools` |
| Rust | 1.98 (Windows) / 1.99 (WSL) |
| Node | 24 (Windows) / 26 (WSL) |
| Java | 8 (Windows) / 21 (WSL) |
| Half-Life | Steam AppID 70, `PatchVersion=1.1.2.2` |
| Ruta HL | `C:\Program Files (x86)\Steam\steamapps\common\Half-Life` |

## 2. Adaptaciones respecto al prompt original

- Ubuntu → **Arch Linux en WSL2**: los paquetes `apt` se traducen a `pacman`
  (`sdl2`, `freetype2`, `fontconfig`, `opus`, `bzip2`, `cmake`, `ninja`, `clang`,
  `valgrind`, `jdk21-openjdk`).
- 32 bits (i686) requiere habilitar `[multilib]` e instalar `lib32-*`.
- El proyecto vive en la raíz del repo `goldrust`, no en `~/hl-rust`.
- Se mantiene además un build MSVC x86 para comparar con el `hl.exe` original.

## 3. Repos vendor (commits fijados)

| Repo | Commit | Rama | Licencia |
|---|---|---|---|
| xash3d-fwgs | _pendiente_ | | GPL-3.0 |
| hlsdk-portable | _pendiente_ | | HL SDK |
| halflife | _pendiente_ | | HL SDK |
| ReHLDS | _pendiente_ | | GPL-3.0 |

## 4. Build

_pendiente_

## 5. Assets

_pendiente_ (manifest de hashes en `docs/assets-manifest.txt`)

## 6. Verificación funcional (criterio de éxito)

- [ ] Xash3D arranca con `-dev 2` sin errores críticos.
- [ ] Carga `c1a0`.
- [ ] Movimiento, disparo.
- [ ] Guardar/cargar partida.

## 7. Incidencias y riesgos

_pendiente_
