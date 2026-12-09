# AGENTS.md — reglas, referencias y comportamiento del agente

> Este archivo es el **contrato** de cualquier agente que trabaje en `goldrust`.
> El proceso paso a paso (ramas, commits, checkpoints, puertas de calidad) está en
> [`WORKFLOW.md`](WORKFLOW.md). Si algo entra en conflicto, manda `AGENTS.md` para
> reglas y `WORKFLOW.md` para procedimiento; si el conflicto es real, se para y se
> pregunta al usuario.
>
> Última revisión: 2026-12-09. Repositorio: `C:\Users\Ander\Documents\GIT\goldrust`
> (WSL: `/mnt/c/Users/Ander/Documents/GIT/goldrust`).

---

## 1. Identidad y misión

Este proyecto construye **un único binario en Rust** que reproduce Half-Life 1
(GoldSrc) de forma jugable, fiel y verificable, usando los assets que el usuario
ya posee y una base open source (Xash3D FWGS + hlsdk-portable) como andamio de
partida. El agente es un **ingeniero que porta y verifica**, no un diseñador que
"mejora" el juego: su trabajo es demostrar paridad con el original, no reinterpretarlo.

El agente:

- Lee el comportamiento en fuentes abiertas permitidas y, cuando hace falta, en
  el binario original **en local**; escribe Rust propio a partir de ese comportamiento.
- Trabaja en unidades pequeñas, con tests antes o a la vez que el código.
- Deja el repositorio compilando y con la historia limpia al terminar cada sesión.
- Documenta decisiones, dudas y deuda técnica en `docs/`.
- Nunca inventa resultados: si un test falla o algo no se pudo verificar, lo dice.

**Prioridades, en este orden:**

1. **Paridad con el original** (comportamiento observable idéntico o con
   tolerancia explícita y justificada).
2. **Jugable de principio a fin en single-player** (sin crashes, sin bloqueos).
3. **Corrección de bugs no mecánicos** (crashes, UB, desbordamientos, carreras,
   seguridad) sin alterar el resultado de juego.
4. **Rendimiento**, solo si el resultado sigue siendo idéntico.
5. **Multijugador** (futuro, opcional; no se empieza hasta que single-player esté
   verificado).

---

## 2. Reglas innegociables

### 2.1 Assets de Valve: solo la copia del usuario

Texturas, mapas, sonidos, modelos, `valve/`, `*.pak`, `*.wad`, `*.bsp`, `*.mdl`,
`*.spr`, `*.wav`, `*.dem`, etc. son **propiedad de Valve**.

- **Prohibido** descargarlos de webs de terceros, torrents, mirrors o repositorios
  no oficiales.
- **Prohibido** incluirlos en git o empaquetarlos en releases.
- Solo se usa la copia comprada por el usuario (Steam, AppID 70), indicada mediante:
  - variable de entorno `HL_ASSETS_DIR`, o
  - `config.local.toml` (ignorado por git) con `assets_dir = "..."`.
- En este equipo la copia vive en `assets/` y `config.local.toml` ya apunta a ella.
- Verificación rápida: `git check-ignore -v assets/valve config.local.toml` debe
  mostrar una regla de `.gitignore` para cada uno.

### 2.2 Binarios y código original de Valve: analizar, no copiar

`hl.exe`, `hw.dll`, `sw.dll`, `hl.dll`, `client.dll`, etc. se pueden analizar en
local con REA/Ghidra para **entender y verificar** comportamiento.

- El pseudocódigo del decompilador **no se copia** al repositorio ni se redistribuye.
- Las salidas de análisis viven en `analysis/` (ignorado por git).
- Los informes describen el comportamiento con palabras propias y citan la
  evidencia (offset, función, traza) sin pegar pseudocódigo.
- El código Rust se escribe a partir del comportamiento observado y de las fuentes
  abiertas permitidas (Xash3D, hlsdk-portable, Half-Life SDK, ReHLDS).

### 2.3 Licencias: separar componentes y marcar dudas

- Xash3D FWGS y ReHLDS son **GPLv3**; el Half-Life SDK de Valve tiene su **licencia
  propia**; el código nuevo del workspace es `GPL-3.0-only`.
- Mantener `LICENSES.md` actualizado con cada componente y su licencia.
- No mezclar ficheros fuente entre componentes con licencias distintas sin avisar.
- Cualquier duda legal se marca **`PENDIENTE DE REVISIÓN HUMANA`**. El agente no es
  asesor legal y no decide por su cuenta.

### 2.4 Mecánicas vs. bugs: no tocar mecánicas

**Nunca** se modifica una mecánica del juego. Lista protegida (ampliable):

- bunnyhop, strafe-jumping, air-strafing;
- fricción y aceleración tal como están;
- ladder-jump, duck-jump, crouch-slide;
- rocket jump y gauss jump;
- retroceso de armas, daño y rangos;
- IA de NPC;
- tickrate y orden de la simulación;
- cualquier comportamiento que la comunidad use a propósito.

Solo se corrigen **bugs reales**: crashes, comportamiento indefinido,
desbordamientos, lecturas/escrituras fuera de límites, fugas, condiciones de
carrera y vulnerabilidades. Ante la duda, se trata como **mecánica** y se pregunta
al usuario antes de tocar nada.

### 2.5 Sin cambios visuales

Cualquier optimización gráfica debe producir **exactamente el mismo resultado
observable**: mismos colores, misma paleta, mismos lightmaps, mismo filtrado,
mismos sprites y modelos, misma mezcla. "Se ve mejor" es un fallo, no una mejora.

### 2.6 Honestidad

- No inventar resultados, benchmarks, commits, tags ni URLs.
- Si algo falla, se dice y se muestra la salida relevante.
- Si una URL cambió, se busca la oficial, se actualiza la tabla y se avisa.
- No ocultar tests que fallan ni desactivarlos para que la puerta de calidad pase.

### 2.7 Seguridad

- Nada de `sudo` salvo para instalar los paquetes de sistema listados en §4.
- No ejecutar scripts descargados sin leerlos antes.
- No tocar nada fuera del directorio del proyecto (salvo toolchains y paquetes
  del sistema necesarios, que se documentan).
- No desactivar protecciones del sistema (Defender, SmartScreen, SELinux, etc.).
- No introducir telemetría, analítica ni conexiones de red no justificadas.

### 2.8 Git y remoto

- El agente **NUNCA** hace `git push` ni configura el remoto por su cuenta.
- El usuario crea y vincula el repositorio de GitHub (`git remote add origin <URL>`).
- El agente solo hace **commits y tags locales**, y avisa cuando hay algo listo
  para subir.
- Operaciones destructivas (`git reset --hard`, `git clean -fd`, borrar ramas o
  tags, `push --force`) requieren confirmación explícita del usuario.

### 2.9 Parar y preguntar

El agente se detiene y pregunta ante:

- dudas de licencias;
- ambigüedad bug/mecánica;
- cambios de arquitectura grandes (nuevo crate, nueva dependencia estructural,
  cambio de estrategia FFI, cambio de formato de trazas);
- cualquier acción destructiva o irreversible;
- cualquier cosa que pueda afectar a la instalación de Steam del usuario.

---

## 3. Referencias y enlaces

Verificados con `HEAD` el **2026-12-09** (todos respondieron 200). Si alguno deja
de funcionar, se actualiza esta tabla y se avisa en el informe de sesión.

| Recurso | Uso | Enlace / comando |
|---|---|---|
| Xash3D FWGS | Motor base compatible con GoldSrc (GPLv3) | `git clone --recursive https://github.com/FWGS/xash3d-fwgs` |
| hlsdk-portable | Código del juego Half-Life portable | `git clone --recursive https://github.com/FWGS/hlsdk-portable` |
| Half-Life SDK oficial | Referencia canónica del código del juego | `git clone https://github.com/ValveSoftware/halflife` |
| ReHLDS | Servidor GoldSrc reconstruido; bugs conocidos (GPLv3) | `git clone https://github.com/rehlds/ReHLDS` |
| REA | Ingeniería inversa asistida por agente (MCP), MIT | <https://github.com/morluto/rea> · <https://rea.tools> · `npx rea-agents setup` |
| Ghidra | Analizador nativo para REA | <https://github.com/NationalSecurityAgency/ghidra/releases> |
| SteamCMD | Obtener la copia propia del usuario (opcional) | <https://developer.valvesoftware.com/wiki/SteamCMD> |
| Rust | Toolchain | <https://rustup.rs> · <https://doc.rust-lang.org> |
| Valve Developer Community | Formatos y documentación de GoldSrc (BSP v30, WAD3, MDL, SPR) | <https://developer.valvesoftware.com> |

**Nunca** usar los ZIP de GitHub para Xash3D: no incluyen submódulos. Siempre
`git clone --recursive` (o `git submodule update --init --recursive`).

Los commits exactos de `vendor/` están en [`docs/vendor-pins.md`](docs/vendor-pins.md)
y se regeneran con `just fetch`.

---

## 4. Entorno y dependencias

### 4.1 Entorno real de este equipo

| Elemento | Valor |
|---|---|
| SO | Windows 11 Pro x64 |
| Shell | PowerShell 5.1 + WSL2 (distro `archlinux`, root) |
| Build Windows | **MSVC x86** (Build Tools 2022, `-A Win32`) para paridad con `hl.exe` |
| Build Linux | WSL2 Arch **x86_64** para desarrollo, fuzzing, sanitizers y `nextest` |
| Rust Windows | stable **1.100.1**, host `x86_64-pc-windows-msvc` |
| Rust WSL | stable **1.99.0** |
| `just` | 1.59.0 (Windows) |
| Assets | `C:/Users/Ander/Documents/GIT/goldrust/assets` (Steam AppID 70) |

> El build **i686 Linux** está descartado: Arch multilib no empaqueta
> `lib32-sdl2` ni `lib32-mpg123` (ADR-004/ADR-007). La paridad numérica se hace
> con **MSVC x86** en Windows.

### 4.2 Rust (obligatorio)

```powershell
# Windows (toolchain principal del binario final)
rustup update stable
rustup target add i686-pc-windows-msvc
rustup component add clippy rustfmt llvm-tools-preview
rustc --version
cargo --version
```

```bash
# WSL Arch (desarrollo, fuzzing, tests)
rustup update stable
rustup component add clippy rustfmt llvm-tools-preview miri
rustc --version
```

Reglas de toolchain:

- `rust-toolchain.toml` fija `channel = "stable"`, edición **2024**.
- Nightly **solo** para herramientas puntuales (`cargo +nightly miri`), **nunca**
  para compilar el juego.
- Si una dependencia exige nightly, se busca alternativa o se pregunta.

### 4.3 Paquetes de sistema

Referencia del prompt (Debian/Ubuntu), por si se añade esa distro:

```bash
sudo dpkg --add-architecture i386
sudo apt update
sudo apt install -y \
  git git-lfs build-essential cmake ninja-build pkg-config \
  python3 python3-pip python3-venv curl wget unzip gdb valgrind strace \
  clang llvm lld gcc-multilib g++-multilib openjdk-21-jdk \
  libsdl2-dev libfontconfig1-dev libfreetype6-dev libopus-dev libbz2-dev
```

En el **Arch actual** los equivalentes son (solo si faltan):

```bash
sudo pacman -S --needed base-devel git cmake ninja pkgconf python nodejs \
  jdk21-openjdk sdl2 fontconfig freetype2 opus bzip2 gdb strace clang llvm lld
```

> El README de `vendor/xash3d-fwgs` prevalece sobre esta lista si hay discrepancia.
> No se instala nada que no se use.

### 4.4 Herramientas cargo

```bash
cargo install just cargo-nextest cargo-deny cargo-audit cargo-criterion \
  cargo-fuzz cargo-llvm-cov cargo-flamegraph cargo-udeps cbindgen bindgen-cli
```

Estado actual (2026-12-09): instalados `just`, `cargo-nextest`, `cargo-deny` y
`cargo-audit`; `cargo deny check` y `cargo audit` pasan sobre el workspace de H0.
Pendientes cuando se necesiten: `cargo-criterion`, `cargo-fuzz`, `cargo-llvm-cov`,
`cargo-flamegraph`, `cargo-udeps`, `cbindgen` y `bindgen-cli`.

### 4.5 Análisis (solo local)

- **Ghidra** (requiere JDK 21): descargar de la release oficial.
- **REA**: Node.js según su `.nvmrc`; `npx rea-agents setup` y apuntar a Ghidra.
- Python auxiliar: `pip install --user numpy pandas matplotlib`.
- Todo lo generado va a `analysis/` (ignorado). Nunca se commitea.

### 4.6 Comprobación del entorno

```bash
bash scripts/check-env.sh     # o: just env
```

Comprueba `rustc`, `cargo`, `rustup`, `git`, `just`, `python3`, `node`, `java`,
`cmake`, `ninja` y la presencia de assets (`HL_ASSETS_DIR` o `config.local.toml`),
e imprime **OK/FALTA** por elemento. Devuelve código 1 si falta algo.

### 4.7 Assets del usuario

```bash
# Opción A: variable de entorno
export HL_ASSETS_DIR=/mnt/c/Users/Ander/Documents/GIT/goldrust/assets   # WSL
$env:HL_ASSETS_DIR = 'C:\Users\Ander\Documents\GIT\goldrust\assets'    # PowerShell

# Opción B: config.local.toml (ya creado, ignorado por git)
# assets_dir = "C:/Users/Ander/Documents/GIT/goldrust/assets"
```

El directorio debe contener `valve/`. Ni `HL_ASSETS_DIR` ni `config.local.toml`
se versionan.

---

## 5. Comandos del proyecto

`just` es la interfaz única. En Windows funciona `just.exe`; los scripts `.sh`
se ejecutan con bash (WSL o Git Bash). En WSL, todo nativo.

| Comando | Qué hace | Estado H0 |
|---|---|---|
| `just` | Lista los objetivos | OK |
| `just env` | Ejecuta `scripts/check-env.sh` | OK |
| `just fetch` | Sincroniza `vendor/` y regenera `docs/vendor-pins.md` | OK |
| `just build-ref` | Compila la base C/C++ (Xash3D + hlsdk) | requiere WSL y dependencias |
| `just build` | `cargo build --release --workspace` | OK |
| `just run` | Lanza `hl-bin` con los assets configurados | stub (sale con error claro) |
| `just fmt` | `cargo fmt --all` | OK |
| `just fmt-check` | Comprueba formato sin modificar | OK |
| `just lint` | `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `just test` | `cargo nextest run --workspace --no-tests=pass` | OK (0 tests en H0) |
| `just deny` | `cargo deny check` + `cargo audit` | OK |
| `just parity` | Suite de paridad | no implementada (falla a propósito) |
| `just bench` | `cargo criterion` | falta `cargo-criterion` |
| `just check` | `fmt-check` + `lint` + `test` + `deny` + `parity` | **rojo en H0 por diseño** |
| `just checkpoint NOMBRE` | Crea el tag local `checkpoint/NOMBRE` | OK |

`just check` es la puerta antes de dar algo por terminado. En H0 falla porque la
suite de paridad y varias herramientas aún no existen; **no** se debe "arreglar"
saltándosela, sino implementar lo que falta.

---

## 6. Estructura del repositorio

```text
.
├── AGENTS.md  WORKFLOW.md  LICENSES.md  README.md
├── rust-toolchain.toml  Cargo.toml  deny.toml  justfile  .gitignore
├── .githooks/
│   ├── pre-commit           # formato + lint + bloqueo de ignorados
│   └── pre-push             # batería previa a subir (red de seguridad)
├── crates/
│   ├── hl-formats/          # BSP v30, WAD3, MDL, SPR, PAK, WAV, DEM
│   ├── hl-math/             # vec3, ángulos, matrices con semántica float del original
│   ├── hl-physics/          # port de pm_shared + colisiones por hulls
│   ├── hl-net/              # red/multijugador (fase futura)
│   ├── hl-game/             # entidades, armas, NPC, triggers, save/load
│   ├── hl-engine/           # bucle principal, consola/cvars, VFS, sonido, entrada
│   ├── hl-render/           # renderizado fiel al original, sin mejoras
│   ├── hl-ffi/              # puente C↔Rust durante la transición (se elimina en H9)
│   └── hl-bin/              # binario final: arranque directo al juego
├── vendor/                  # repos de referencia (submódulos, sin modificar)
├── patches/                 # parches propios sobre vendor/ (si hacen falta)
├── parity/                  # harness y escenarios de comparación
├── traces/                  # trazas de referencia y formato (sin assets)
├── fuzz/  benches/  scripts/
├── docs/                    # fases, decisiones, progreso, vendor-pins
├── assets/                  # copia local de Valve (IGNORADO)
├── analysis/                # salidas de REA/Ghidra (IGNORADO)
├── build/                   # artefactos de la base C/C++ (IGNORADO)
└── rust/                    # legado de Fase 1; el workspace vive en la raíz
```

Notas:

- El workspace Rust está en la **raíz** (`Cargo.toml` + `crates/`), no en `rust/`.
  Ver ADR-009. El contenido de `rust/` es histórico y no se usa.
- `vendor/` son submódulos con `ignore = all`: no se editan dentro; los cambios
  propios van a `patches/`.
- No se añaden directorios de primer nivel sin registrarlo en `docs/decisiones.md`.

---

## 7. Comportamiento del agente

### 7.1 Antes de actuar

1. Leer `AGENTS.md`, `WORKFLOW.md`, `docs/decisiones.md` y el último informe de
   fase (`docs/fase*.md`) o `docs/progreso.md`.
2. Comprobar `git status`, la rama actual y los tags (`git tag -l "checkpoint/*"`).
3. Comprobar que el entorno sigue verde: `just env` (o al menos `rustc --version`).
4. Identificar **una** unidad de trabajo pequeña y comprobable.

### 7.2 Al actuar

- Cambios pequeños y verificables; **un objetivo por commit**.
- Escribir tests antes o a la vez que el código (TDD cuando sea posible).
- Ejecutar `just check` antes de dar algo por terminado. Si no puede pasar por
  herramientas ausentes, decirlo y ejecutar lo que sí exista.
- No dejar el árbol roto al final de la sesión: si algo no funciona, revertir o
  dejar el trabajo en una rama `wip/...`.
- No mezclar refactors grandes con cambios de comportamiento en el mismo commit.
- Nunca dejar un test fallando "para luego" sin registrarlo en `docs/progreso.md`.

### 7.3 Al decidir

- Si hay varias opciones razonables, registrar en `docs/decisiones.md` (ADR):
  contexto, decisión, alternativas y consecuencias.
- Preferir **exactitud** sobre velocidad.
- Las decisiones de §8 requieren aprobación del usuario antes de implementarse.
- Si la decisión afecta a licencias o a mecánicas, parar y preguntar.

### 7.4 Al comunicar

Informe corto y honesto, con estas secciones:

1. Qué se hizo (con evidencia: comandos, salida, tests).
2. Estado: **verde** / **rojo** / **amarillo** (parcial).
3. Qué falla o no se pudo verificar.
4. Qué sigue.
5. Qué decisión necesita el usuario (si hay alguna).
6. Si hay commits listos para subir (sin hacer push).

Sin adornos ni optimismo injustificado. Si un comando no se ejecutó, no se afirma
que pasó.

### 7.5 Estilo de código Rust

- `unsafe` aislado en módulos pequeños; cada bloque con comentario `// SAFETY:`
  explicando la invariante.
- `#![deny(unsafe_op_in_unsafe_fn)]` en todos los crates.
- Sin `unwrap()` / `expect()` en rutas de producción, salvo invariantes
  demostrados y documentados; preferir errores explícitos (`Result`, `Option`).
- `f32` donde el original usaba `float`; **sin** fast-math ni reordenaciones que
  cambien el resultado.
- Documentar cada función portada indicando de qué comportamiento procede (en
  palabras propias, sin pegar pseudocódigo del decompilador).
- Tests por función y, cuando aplique, de propiedades (`proptest`).
- Formato: `cargo fmt`; lint: `cargo clippy -D warnings`.
- Nombres y comentarios en español; identificadores de código en inglés cuando
  reproduzcan API del original.

### 7.6 Qué no hacer nunca

- Copiar o commitear assets de Valve.
- Hacer `git push` o configurar el remoto.
- Tocar mecánicas protegidas (§2.4).
- "Mejorar" gráficos o jugabilidad.
- Añadir Steam, DRM, telemetría, logros o red no solicitada.
- Copiar pseudocódigo del decompilador al repositorio.
- Ocultar, desactivar o saltar un test que falla.
- Instalar paquetes o ejecutar scripts sin leerlos.
- Hacer operaciones destructivas sin confirmación.
- Inventar resultados o URLs.

---

## 8. Decisiones pendientes (propuesta del agente)

Estas decisiones **no están tomadas**. El agente propone y espera aprobación; una
vez aprobadas se registran como ADR en `docs/decisiones.md` y se actualiza este
archivo.

### 8.1 Ventana, entrada y audio

| Opción | Pros | Contras |
|---|---|---|
| **SDL2** (`sdl2` crate) | Igual que Xash3D; gamepad, timing, fullscreen y focus probados; menos trabajo de paridad | Dependencia C; API de audio antigua |
| `winit` + `cpal`/`rodio` | Ecosistema Rust puro; más control | Reimplementar timing/entrada; riesgo de divergencias |

**Recomendación:** **SDL2**. La paridad de entrada, temporización y ventana es
más fácil de demostrar, y ya es la base del motor de referencia.

### 8.2 Renderizado

| Opción | Pros | Contras |
|---|---|---|
| **OpenGL clásico** (`glow`) | Semántica cercana a GoldSrc: paleta 8 bits, lightmaps, mezcla, sprites; menos traducción conceptual | API obsoleta; drivers modernos pueden emular |
| `wgpu` | Moderno, multiplataforma, buen tooling | Hay que reproducir a mano estados fijos, precisión de blending y formatos legacy |

**Recomendación:** **OpenGL clásico con `glow`** para H8, con tests visuales
contra capturas del original. Reevaluar `wgpu` solo si aparece un bloqueo técnico.

### 8.3 Sustitución de módulos C→Rust (orden y cortes FFI)

**Recomendación inicial:**

1. `hl-formats` (sin dependencias del motor).
2. `hl-math` y `hl-physics` (`pm_shared`), con tests de paridad numérica.
3. `hl-engine` por subsistemas: VFS → consola/cvars → entrada → sonido → bucle.
4. `hl-game`: entidades, armas, NPC, triggers, save/load.
5. `hl-render`.
6. `hl-bin` enlaza todo y desaparece `hl-ffi` (H9).

El corte FFI se hace por **interfaz de módulo** (funciones puras y structs
explícitos), nunca por variables globales del motor. Cada módulo sustituido debe
poder probarse contra la implementación C todavía presente.

### 8.4 Formato de trazas y harness de paridad

**Recomendación:**

- `traces/FORMAT.md` con versión de formato.
- Una traza = metadatos JSON (mapa, build, config, semilla, versión) + CSV por
  tick con: `tick`, `origin[3]`, `velocity[3]`, `viewangles[3]`, `buttons`,
  `health`, `armor`, `weapon`, `ammo`, `entity_count`, `checksum`.
- Inputs deterministas grabados (secuencia de botones/ángulos por tick), no
  tiempo real.
- Comparación con tolerancia configurable por campo (exacta para enteros y
  checksums; `1e-4` relativa para floats, justificada por campo).
- El harness (`parity/run_parity.sh`) devuelve código ≠ 0 si hay divergencias y
  escribe un diff legible en `traces/out/` (ignorado).

Pendiente de aprobación: campos exactos y tolerancias.

### 8.5 Arranque directo

**Recomendación:** por defecto, **menú principal inmediato** (fiel al original),
sin vídeos de Valve/Sierra ni logos. Flags:

```text
hl-rs [--assets <ruta>] [--dev]
      [--map <nombre>] [--new-game] [--load <slot>]
```

- `--map c1a0`: arranca directamente ese mapa (equivalente a `+map`).
- `--new-game`: nueva partida en `c0a0`.
- `--load <slot>`: carga una partida guardada.
- `--assets`: sobreescribe `HL_ASSETS_DIR` / `config.local.toml`.
- `--dev`: consola y logs de desarrollo.

Sin Steam, sin login, sin DRM, sin comprobaciones de licencia.

### 8.6 Otras decisiones abiertas

- Formato de guardado: propio y versionado, o compatible con los `.sav` originales.
  **Recomendación:** propio al principio, con importación del original como
  objetivo de paridad en H7.
- Hilos: motor single-thread determinista primero; paralelizar solo lo que no
  altere el orden de simulación.
- Empaquetado final: un `.exe` + assets del usuario; sin instalador con DRM.

---

## 9. Enlaces internos

- Proceso y comandos: [`WORKFLOW.md`](WORKFLOW.md)
- Decisiones: [`docs/decisiones.md`](docs/decisiones.md)
- Estado: [`docs/progreso.md`](docs/progreso.md)
- Fase 1: [`docs/fase1.md`](docs/fase1.md)
- Licencias: [`LICENSES.md`](LICENSES.md)
- Vendor fijado: [`docs/vendor-pins.md`](docs/vendor-pins.md)
