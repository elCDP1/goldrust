# Registro de decisiones (ADR)

Formato: cada decisión con contexto, decisión, alternativas y consecuencias.
Las decisiones con implicaciones legales se marcan `PENDIENTE DE REVISIÓN HUMANA`.

---

## ADR-001 — Plataforma: Windows 11 + WSL2 (Arch) + MSVC x86

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** El prompt asume Ubuntu 22.04+. El equipo real es Windows 11 Pro x64
(16 hilos, 7.6 GB en WSL, 48.5 GB libres en `C:`), con WSL2 y una única distro
instalada: **Arch Linux** (no Ubuntu), MSVC Build Tools 2022 en `C:\BuildTools`,
Rust 1.98/1.99, Node 24/26, CMake, GCC 16, clang, Java 21 en WSL.

**Decisión.**
- El **repositorio** vive en Windows: `C:\Users\Ander\Documents\GIT\goldrust`
  (accesible desde WSL como `/mnt/c/Users/Ander/Documents/GIT/goldrust`). Así el
  usuario puede usar su Git GUI y las herramientas de Windows.
- El **build Linux** (motor + game DLL, fuzzing, sanitizers, `nextest`, `valgrind`)
  se hace dentro de WSL2 Arch.
- El **build Windows x86 con MSVC** se hará como contrapartida de paridad frente a
  `hl.exe` original (misma ABI/compilador que el oráculo).
- Los **assets** se leen/copian desde la instalación de Steam del usuario, nunca
  desde internet.

**Alternativas descartadas.**
- Instalar Ubuntu en WSL: más fiel al prompt, pero añade ~2–3 GB y otro entorno;
  Arch ya trae toolchain moderna. Se puede añadir después si el multilib de Arch
  resulta problemático.
- Build nativo solo Windows: pierde `valgrind`, sanitizers y `cargo nextest`/fuzz
  cómodos.

**Consecuencias.**
- Hay que habilitar `[multilib]` en Arch para objetivos i686 (32 bits).
- El I/O sobre `/mnt/c` es más lento que en el FS nativo de Linux; aceptable para
  este tamaño de proyecto.
- Dos cadenas de compilación ⇒ documentar diferencias de FP (x87 vs SSE) en Fase 3.

---

## ADR-002 — `vendor/` como submódulos git con `ignore = all`

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** Necesitamos xash3d-fwgs, hlsdk-portable, halflife y ReHLDS fijados a
commits concretos, sin ensuciar el repo con su código ni con sus artefactos de build.

**Decisión.** Los cuatro repos entran como **submódulos** en `vendor/`, con
`ignore = all` en `.gitmodules` (no vemos dirty/untracked dentro). Nuestros cambios
van a `patches/`, nunca dentro del submódulo.

**Alternativas.** Clones ignorados + lockfile (`bootstrap.sh`): también válido, pero
los submódulos fijan el commit de forma nativa y `git submodule update --init
--recursive` es el comando estándar.

**Consecuencias.** Clonar requiere red y `--recursive`; se documenta en README.

---

## ADR-003 — Assets: copia local, no enlace a Steam

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** El motor necesita escribir en el gamedir (configs, saves) y queremos
sustituir `dlls/hl.so` por nuestra compilación. Escribir en la instalación de Steam
del usuario es inaceptable.

**Decisión.** Copiar `valve/` (≈538 MB) a `assets/valve/` con `robocopy`, y trabajar
sobre la copia. `assets/` está en `.gitignore`. Se genera
`docs/assets-manifest.txt` con tamaños + hashes (solo hashes).

**Alternativas.** Junction/symlink a Steam (ahorra 538 MB pero arriesga modificar la
instalación y rompe la reproducibilidad); overlay de solo lectura (complejo).

**Consecuencias.** 538 MB extra en disco; a cambio, Steam queda intacto y podemos
iterar sobre `assets/` sin miedo.

---

## ADR-004 — Orden de build: primero x86_64 jugable, luego i686 para paridad

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** El oráculo (`hl.exe`) es un binario x86 de 32 bits compilado con MSVC.
La paridad bit a bit depende de la precisión FP (x87 vs SSE) y del redondeo.

**Decisión.** Fase 1 valida la base con **x86_64** (camino más corto y estable:
SDL2/freetype/opus nativos, sin multilib). En cuanto funcione, se añade el build
**MSVC x86** para comparar de verdad contra el original. La suite de paridad se
corre sobre MSVC x86, no sobre x86_64.

**Hallazgo (2026-12-09).** El i686 Linux es inviable en Arch tal cual: `multilib`
no empaqueta `lib32-sdl2` ni `lib32-mpg123`. Opciones: compilar SDL2 de 32 bits a
mano, añadir una distro Ubuntu/Debian en WSL, o usar MSVC x86. Se elige MSVC x86
(ADR-007) por ser además el compilador del oráculo.

**Consecuencias.** Dos configuraciones que mantener (Linux x86_64 para iterar y
herramientas; Windows x86 para paridad). Los scripts se parametrizan.

---

## ADR-005 — Ubicación del proyecto: raíz del repo = raíz del proyecto

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** El prompt propone `~/hl-rust/` con subcarpetas. El usuario ya tiene un
repo git en `goldrust`.

**Decisión.** Usar la raíz del repo como `hl-rust/`: `vendor/`, `assets/`,
`analysis/`, `traces/`, `parity/`, `rust/`, `scripts/`, `patches/`, `docs/`.
Sin nivel extra de anidamiento.

---

## ADR-006 — Trazas: CSV versionable; demos y volcados fuera de git

**Fecha:** 2026-12-09
**Estado:** aceptada (formato concreto en Fase 2)

**Contexto.** Las demos `.dem` pueden contener datos derivados de assets y son
pesadas; los CSV de estado por frame son ligeros y auditables.

**Decisión.** `traces/**/*.csv` y `*.json` se versionan; `traces/demos/` y
`traces/raw/` quedan ignorados. El formato se especifica en `traces/FORMAT.md`
(Fase 2).

---

## ADR-007 — Build de paridad x86: MSVC x86 en Windows

**Fecha:** 2026-12-09
**Estado:** aceptada (implementación en Fase 2)

**Contexto.** El oráculo es `hl.exe` (PE x86, MSVC). Arch multilib no permite
construir Xash3D/hlsdk i686 con SDL2 (faltan `lib32-sdl2`, `lib32-mpg123`).

**Decisión.** El build de paridad será **Xash3D FWGS + hlsdk-portable compilados
con MSVC x86** (Build Tools 2022, `-A Win32`), ejecutados sobre Windows con los
assets del usuario. Se conserva el build Linux x86_64 para desarrollo, fuzzing,
sanitizers y `nextest` (no para paridad numérica).

**Alternativas.** Añadir Ubuntu WSL y usar `libsdl2-dev:i386` (fiel al prompt,
pero otro entorno y no coincide con el compilador del oráculo); compilar SDL2
i686 desde fuente (frágil).

**Consecuencias.** Hay que resolver dependencias Windows (SDL2 dev para MSVC,
posiblemente vía vcpkg o binario oficial de libsdl.org). Se documentará en Fase 2.

---

## ADR-008 — Configuración limpia para tests deterministas

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** La copia de `valve/` incluye el `config.cfg` y los `SAVE/` del
usuario. Esos valores (sensibilidad, binds, cvars gráficas) alteran el cliente y
no son reproducibles.

**Decisión.** Para Fase 2/3, los escenarios de paridad usarán un `config.cfg` de
referencia versionado en `parity/configs/` y arrancarán con `-nowriteconfig`, de
modo que el estado del usuario no contamine las trazas. Los saves personales no
se usarán.

---

## ADR-009 — Workspace Rust en la raíz (`crates/`), no en `rust/`

**Fecha:** 2026-12-09
**Estado:** aceptada; sustituye la parte de ADR-005 relativa a `rust/`

**Contexto.** ADR-005 mantuvo la raíz del repo como raíz del proyecto, pero el
workspace Cargo se había previsto dentro de `rust/`. El prompt de gobierno
(H0) define la estructura con `Cargo.toml` en la raíz y `crates/hl-*`. Mantener
`rust/` duplicaría manifiestos y confundiría a los agentes.

**Decisión.** El workspace vive en la raíz:

- `Cargo.toml` (workspace, `resolver = "3"`, edición 2024) en la raíz;
- crates en `crates/hl-{formats,math,physics,net,game,engine,render,ffi,bin}`;
- `rust-toolchain.toml`, `deny.toml` y `justfile` en la raíz.

El contenido de `rust/` queda como legado de Fase 1 y no se usa ni se amplía.

**Alternativas.** Mantener `rust/` como workspace y dejar la raíz solo para docs
(descartada: más profundidad, rutas dobles, choque con `vendor/` y `asssets/`).

**Consecuencias.** Hay que actualizar README y enlaces; `cargo` se ejecuta siempre
desde la raíz del repo.

---

## ADR-010 — El agente automatiza la captura del oráculo

**Fecha:** 2026-12-09
**Estado:** aceptada

**Contexto.** La paridad necesita trazas del Half-Life original de Steam y del
build MSVC x86. El usuario prefiere no tener que grabar a mano y solo aporta los
assets comprados.

**Decisión.** El agente se encarga de:

- configurar REA/Ghidra y el build MSVC x86 cuando haga falta;
- automatizar la captura de trazas con escenarios e inputs deterministas;
- documentar el procedimiento en `traces/FORMAT.md` y `parity/README.md`.

El usuario solo aporta la copia local de los assets (Steam AppID 70) y decide
sobre las cuestiones que requieren confirmación (licencias, mecánicas,
operaciones destructivas).

**Consecuencias.** El agente puede instalar herramientas y descargar binarios de
desarrollo mientras haya espacio en disco, pero no assets de Valve. Toda
herramienta nueva se documenta en `AGENTS.md` §4 y se audita su licencia.
