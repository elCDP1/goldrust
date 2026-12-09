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
**i686** (multilib) y, en Fase 2/3, el build **MSVC x86** para comparar de verdad
contra el original. La suite de paridad se corre sobre i686/MSVC x86, no sobre x86_64.

**Consecuencias.** Dos/tres configuraciones que mantener; los scripts de build las
parametrizan.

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
