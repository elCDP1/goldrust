# Licencias y cumplimiento

Este documento inventaría las licencias de todo lo que se usa en `goldrust`.
**No es asesoramiento legal.** Los puntos marcados como `PENDIENTE DE REVISIÓN HUMANA`
requieren criterio jurídico antes de publicar o distribuir binarios.

## Componentes de terceros

| Componente | Versión / commit | Licencia | Uso en el proyecto |
|---|---|---|---|
| Xash3D FWGS (`vendor/xash3d-fwgs`) | *se fija en Fase 1* | **GPL-3.0** | Motor base (proceso separado) |
| hlsdk-portable (`vendor/hlsdk-portable`) | *se fija en Fase 1* | **Licencia del HL SDK de Valve** (propietaria, no GPL) | Código de juego (game DLL / client DLL) |
| Half-Life SDK oficial (`vendor/halflife`) | *se fija en Fase 1* | **Licencia del HL SDK de Valve** | Referencia canónica del código de juego |
| ReHLDS (`vendor/rehlds`) | *se fija en Fase 1* | **GPL-3.0** | Servidor dedicado de referencia (análisis) |
| REA (`rea-agents`) | *se fija en Fase 1* | **MIT** | Herramienta de ingeniería inversa (solo local) |
| Ghidra | *se fija en Fase 1* | Apache-2.0 | Desensamblado local (solo local) |
| Rust crates | *se fija por `Cargo.lock`* | variable (MIT/Apache-2.0 mayoritariamente) | Nuevo código; auditado con `cargo-deny` |

## Assets y binarios de Valve

- `assets/valve/**`, mapas, WADs, modelos, sonidos, `hl.exe`, `hw.dll`, `sw.dll`,
  `valve/dlls/hl.dll`, `valve/cl_dlls/client.dll`, etc. son **propiedad de Valve**.
- No se versionan ni se redistribuyen. `.gitignore` los excluye explícitamente.
- Solo se usan localmente, a partir de la copia legítima del usuario (Steam AppID 70).

## Separación de componentes

- El **motor** (GPL-3.0) y el **código de juego** (licencia del HL SDK) viven en
  repositorios y procesos distintos; no se mezclan ficheros fuente entre ellos.
- La comunicación motor ↔ game DLL es por la interfaz ABI pública del SDK
  (carga dinámica), no por enlazado estático de código propietario dentro del motor.

## Riesgos / pendientes

- `PENDIENTE DE REVISIÓN HUMANA`: compatibilidad de la **GPL-3.0** del motor con el
  enlace dinámico a una game DLL bajo la licencia del HL SDK. Es el mismo esquema que
  usan Xash3D + hlsdk-portable públicamente, pero conviene validarlo antes de
  distribuir binarios combinados.
- `PENDIENTE DE REVISIÓN HUMANA`: licencia de los nuevos crates Rust si se publican
  como bibliotecas enlazadas con el motor GPL-3.0 (elegir GPL-3.0-compatible).
- No se copia pseudocódigo de decompilador a fuentes del proyecto. Las salidas de
  REA/Ghidra quedan en `analysis/` (ignorado) y los informes las describen con
  palabras propias.
