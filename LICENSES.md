# Licencias y cumplimiento

Este documento inventaría las licencias de todo lo que se usa en `goldrust`.
**No es asesoramiento legal.** Los puntos marcados como `PENDIENTE DE REVISIÓN HUMANA`
requieren criterio jurídico antes de publicar o distribuir binarios.

## Componentes de terceros

| Componente | Versión / commit | Licencia | Uso en el proyecto |
|---|---|---|---|
| Xash3D FWGS (`vendor/xash3d-fwgs`) | `6889d58563b8c53ba141bcfc83eac42f778b438a` | **GPL-3.0** | Motor base (proceso separado) |
| hlsdk-portable (`vendor/hlsdk-portable`) | `b562490665c48d273f352d62228577cd003c4d92` | **Licencia del HL SDK de Valve** (propietaria, no GPL) | Código de juego (game DLL / client DLL) |
| Half-Life SDK oficial (`vendor/halflife`) | `b1b5cf5892918535619b2937bb927e46cb097ba1` | **Licencia del HL SDK de Valve** | Referencia canónica del código de juego |
| ReHLDS (`vendor/rehlds`) | `8305936010ccd038af7665a17527df5c53965f58` | **GPL-3.0** | Servidor dedicado de referencia (análisis) |
| REA (`rea-agents`) | herramienta local, sin pin | **MIT** | Herramienta de ingeniería inversa (solo local) |
| Ghidra | herramienta local, sin pin | Apache-2.0 | Desensamblado local (solo local) |
| Rust crates | *se fija por `Cargo.lock`* | variable (MIT/Apache-2.0 mayoritariamente) | Nuevo código; auditado con `cargo-deny` |
| Workspace `goldrust` (`crates/`) | `0.0.0` (H0) | **GPL-3.0-only** | Código propio; `publish = false` |

Los commits exactos de `vendor/` se regeneran con `just fetch` y quedan en
`docs/vendor-pins.md`.

## Assets y binarios de Valve

- `assets/valve/**`, mapas, WADs, modelos, sonidos, `hl.exe`, `hw.dll`, `sw.dll`,
  `valve/dlls/hl.dll`, `valve/cl_dlls/client.dll`, etc. son **propiedad de Valve**.
- No se versionan ni se redistribuyen. `.gitignore` los excluye explícitamente.
- Solo se usan localmente, a partir de la copia legítima del usuario (Steam AppID 70).

## Separación de componentes

- Durante la transición, el **motor** (GPL-3.0) y el **código de juego** (licencia
  del HL SDK) viven en repositorios y procesos distintos; no se mezclan ficheros
  fuente entre ellos.
- La comunicación motor ↔ game DLL es por la interfaz ABI pública del SDK
  (carga dinámica), no por enlazado estático de código propietario dentro del motor.
- El código Rust propio del workspace se distribuye como `GPL-3.0-only` y
  `publish = false`.

## Riesgos / pendientes

- `PENDIENTE DE REVISIÓN HUMANA`: compatibilidad de la **GPL-3.0** del motor con el
  enlace dinámico a una game DLL bajo la licencia del HL SDK. Es el mismo esquema que
  usan Xash3D + hlsdk-portable públicamente, pero conviene validarlo antes de
  distribuir binarios combinados.
- `PENDIENTE DE REVISIÓN HUMANA`: licencia de los nuevos crates Rust si se publican
  como bibliotecas enlazadas con el motor GPL-3.0 (elegir GPL-3.0-compatible).
- `PENDIENTE DE REVISIÓN HUMANA`: el objetivo final H9 es **un único binario 100 %
  Rust** que integra lógica derivada del comportamiento del HL SDK (licencia
  propietaria de Valve) junto con código GPL-3.0. El enlazado estático de ambos
  mundos en un solo binario es una cuestión legal abierta; debe revisarse antes de
  distribuir cualquier build. Hasta entonces, el proyecto es de uso local.
- `PENDIENTE DE REVISIÓN HUMANA`: condiciones exactas de la licencia del Half-Life
  SDK para obras derivadas reescritas en otro lenguaje.
- No se copia pseudocódigo de decompilador a fuentes del proyecto. Las salidas de
  REA/Ghidra quedan en `analysis/` (ignorado) y los informes las describen con
  palabras propias.
