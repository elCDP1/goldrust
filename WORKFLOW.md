# WORKFLOW.md — cómo se trabaja en goldrust

> Este documento describe el **proceso**: descargar, planificar, implementar,
> verificar, commitear, etiquetar y cerrar sesión. Las **reglas** (assets,
> licencias, mecánicas, git, seguridad) están en [`AGENTS.md`](AGENTS.md); aquí
> no se duplican, se enlazan.
>
> Repositorio: `C:\Users\Ander\Documents\GIT\goldrust`
> (WSL: `/mnt/c/Users/Ander/Documents/GIT/goldrust`).
> Última revisión: 2026-12-09.

---

## 0. Antes de empezar una sesión

```bash
cd /mnt/c/Users/Ander/Documents/GIT/goldrust   # WSL
# o: cd C:\Users\Ander\Documents\GIT\goldrust  # PowerShell

git status
git branch --show-current
git log --oneline -5
git tag -l "checkpoint/*"
bash scripts/check-env.sh        # o: just env
```

Comprobar:

- [ ] Rama actual correcta (`main` o `feat/...`/`fix/...`).
- [ ] Árbol limpio o con cambios propios identificados.
- [ ] Entorno verde (o saber qué falta y por qué).
- [ ] Leídos `docs/progreso.md` y la última entrada de `docs/decisiones.md`.

Si el árbol tiene cambios ajenos, **no** se descartan: se investigan o se
pregunta antes de tocarlos.

---

## 1. Ciclo general de trabajo

El ciclo completo, de principio a fin:

1. **Descargar/sincronizar referencias.** `just fetch` clona o actualiza
   `vendor/` con `git clone --recursive` / `git submodule update --init --recursive`
   y registra los commits exactos en `docs/vendor-pins.md`.
   Los assets los aporta el usuario (`HL_ASSETS_DIR` o `config.local.toml`); el
   agente **nunca** los descarga de terceros.
2. **Preparar el repositorio** (solo si no existe). Ver §2.
3. **Planificar la unidad de trabajo.** Elegir **UN** módulo, función o formato
   pequeño y verificable (p. ej. "parser de WAD3", "`PM_Friction`"). Crear rama
   `feat/<módulo>-<descripción>` o `fix/<ámbito>-<descripción>`.
4. **Entender el comportamiento.** Leer las fuentes abiertas de referencia
   (Xash3D, hlsdk-portable, Half-Life SDK, ReHLDS) y, si hace falta, consultar el
   binario original con REA/Ghidra **en local** (solo para entender y verificar;
   nada de copiar pseudocódigo).
5. **Escribir tests primero** (o a la vez): unitarios, de propiedades
   (`proptest`) y de paridad contra trazas del original. Para parsers, tests con
   los archivos reales del usuario y `cargo fuzz`.
6. **Implementar en Rust** (última estable, edición 2024) con FFI mientras el
   resto siga en C.
7. **Verificar** con `just check` (o la parte disponible) y con los tests
   específicos del módulo. Si algo falla, no se hace commit de "terminado": se
   arregla o se revierte.
8. **Commit atómico** (§3) y, si cierra un hito, **tag de checkpoint** (§4).
9. **Registrar**: actualizar `docs/progreso.md` (módulo, estado, % de paridad,
   deuda técnica) y `docs/decisiones.md` si hubo decisiones.
10. **Fusionar** la rama a `main` solo con la puerta de calidad en verde
    (`git merge --no-ff` para conservar la historia de cada unidad).

---

## 2. Repositorio y primer arranque

### 2.1 Si el repositorio ya existe (caso actual)

El repositorio ya existe y tiene historia. **No** se ejecuta `git init` de nuevo.

```bash
git submodule update --init --recursive      # o: just fetch
git config core.hooksPath .githooks          # activa los hooks locales
```

`core.hooksPath` es configuración **local** (no se commitea). Cada clon nuevo
debe ejecutarlo una vez.

### 2.2 Si se creara desde cero (referencia)

```bash
git init -b main
# .gitignore completo antes del primer add
git add .
git commit -m "chore: estructura inicial del proyecto, AGENTS.md y WORKFLOW.md"
```

El usuario crea el repositorio en GitHub y lo vincula:

```bash
git remote add origin <URL-del-repo>
git push -u origin main
```

> **El agente no hace `push` ni configura el remoto.** Solo avisa cuando hay
> commits listos para subir. El `push` lo decide y ejecuta el usuario.

### 2.3 Assets

```bash
# WSL
export HL_ASSETS_DIR=/mnt/c/Users/Ander/Documents/GIT/goldrust/assets

# PowerShell
$env:HL_ASSETS_DIR = 'C:\Users\Ander\Documents\GIT\goldrust\assets'
```

O bien `config.local.toml` (ya existe, ignorado). Verificar:

```bash
bash scripts/check-env.sh
git check-ignore -v assets/valve config.local.toml
```

---

## 3. Ramas y commits

### 3.1 Ramas

| Prefijo | Uso | Ejemplo |
|---|---|---|
| `feat/` | nueva funcionalidad o módulo | `feat/hl-formats-wad3` |
| `fix/` | corrección de bug | `fix/hl-physics-overflow` |
| `test/` | solo tests/paridad | `test/parity-bhop` |
| `docs/` | documentación | `docs/adr-render` |
| `wip/` | experimento que puede romperse | `wip/ffi-experimento` |
| `rescate/` | rama de seguridad antes de algo destructivo | `rescate/20261209-1830` |

`main` debe estar siempre en verde. El trabajo arriesgado va en `wip/...`.

### 3.2 Política de commits

- **Pequeños y atómicos**: un cambio lógico por commit.
- En cada commit el árbol compila y los tests pasan.
- Formato **Conventional Commits en español**: `tipo(ámbito): resumen`.

```text
feat(hl-formats): parser WAD3 con tests
fix(hl-physics): evita overflow en PM_CheckVelocity
test(parity): escenario bhop encadenado
perf(hl-render): evita copia por frame sin cambiar la salida
refactor(hl-engine): separa VFS de la consola
docs(adr): decisión de render con glow
chore(workspace): añade crate hl-net vacío
```

Cuerpo opcional con motivo y evidencia (tests/trazas). **Nunca** incluir
pseudocódigo del decompilador ni assets.

Antes de algo arriesgado: **commit primero**. Para experimentos: rama `wip/`.

Cada commit que cambie comportamiento incluye o actualiza su test de paridad.

### 3.3 Hooks

```bash
git config core.hooksPath .githooks
```

- `.githooks/pre-commit`:
  - rechaza archivos ignorados que se hayan colado (`git add -f` de assets,
    binarios, `config.local.toml`, etc.);
  - si hay `.rs` en el commit: `cargo fmt --all -- --check` y
    `cargo clippy --workspace --all-targets -- -D warnings`.
- `.githooks/pre-push`:
  - `cargo fmt --check`, `clippy`, tests (`nextest` si existe, si no `cargo test`);
  - ejecuta paridad si `parity/escenarios/` tiene contenido.

Los hooks son una red de seguridad para el usuario; no sustituyen a `just check`.

---

## 4. Checkpoints y retrocesos

Un **checkpoint** es un tag anotado sobre un estado estable y verificado. Sirve
para volver a un punto bueno sin reescribir la historia.

### 4.1 Crear y listar

```bash
# Crear un checkpoint (hito estable verificado)
git tag -a checkpoint/fase1-base-compila -m "Base C compila y arranca HL"
# o con el helper del proyecto:
just checkpoint fase1-base-compila

# Ver checkpoints
git tag -l "checkpoint/*"
git show --stat checkpoint/fase1-base-compila
```

### 4.2 Inspeccionar cambios

```bash
# Qué cambió y cuándo en un archivo
git log --oneline --follow -- crates/hl-physics/src/lib.rs
git diff checkpoint/h0-estructura-inicial -- crates/hl-physics/src/lib.rs
```

### 4.3 Restaurar solo unos archivos

```bash
# Restaurar SOLO archivos rotos a un estado bueno (sin tocar el resto)
git restore --source=checkpoint/h0-estructura-inicial -- \
  crates/hl-physics/src/lib.rs crates/hl-physics/src/collision.rs

# Desde un commit concreto
git restore --source=<hash> -- ruta/al/archivo.rs
```

### 4.4 Deshacer commits

```bash
# Deshacer un commit ya hecho sin reescribir la historia
git revert <hash>

# Guardar trabajo a medias sin commit
git stash push -m "descripcion" -- ruta/al/archivo.rs
git stash list
git stash pop
```

### 4.5 Volver todo el proyecto a un checkpoint (destructivo)

Solo con **confirmación explícita del usuario**:

```bash
# 1. Rama de seguridad con el estado actual
git switch -c "rescate/$(date +%Y%m%d-%H%M)"

# 2. Volver a main y moverlo al checkpoint
git switch main
git reset --hard checkpoint/NOMBRE      # DESTRUCTIVO
```

Reglas:

- `git reset --hard`, `git clean -fd`, borrar ramas/tags y `git push --force`
  requieren **confirmación explícita**.
- Preferir `revert` y `restore` frente a reescribir la historia.
- Antes de cualquier operación destructiva, crear rama o tag de rescate.
- El agente nunca hace `push`.

### 4.6 Encontrar el commit que rompió algo

```bash
git bisect start
git bisect bad
git bisect good checkpoint/h0-estructura-inicial
# Automatizar con la suite de tests:
git bisect run cargo test --workspace
git bisect reset
```

---

## 5. Puertas de calidad

### 5.1 Comprobaciones por tipo de cambio

| Tipo de cambio | Obligatorio | Recomendado |
|---|---|---|
| Cualquiera | `just fmt-check`, `just lint` | — |
| Lógica Rust | `just test` | `cargo llvm-cov` |
| Parsers/formatos | `just test` + `cargo fuzz run <objetivo> -- -max_total_time=300` | corpus en `fuzz/corpus/` |
| `unsafe` | `just test` + `cargo +nightly miri test` | revisión manual con `// SAFETY:` |
| Dependencias | `just deny` | `cargo udeps` |
| Comportamiento/motor | `just parity` | `just bench` sin regresión |
| Rendimiento | `just bench` + `cargo flamegraph` | comparar antes/después |
| Release/checkpoint | `just check` completo | prueba jugable manual |

### 5.2 Criterio de aceptación

- **Paridad**: sin divergencias fuera de la tolerancia declarada por campo. Un
  cambio que mejora el rendimiento pero altera la salida se rechaza.
- **Tests**: todos en verde; ningún test desactivado u oculto.
- **Lint**: `-D warnings`, sin excepciones nuevas sin justificar.
- **Dependencias**: sin advisories sin triar, sin licencias incompatibles.
- **Juego**: la base de referencia sigue arrancando y jugando el mapa de prueba.

### 5.3 Estado de las herramientas en H0

`just check` **falla a propósito** hasta que exista la suite de paridad:

- `cargo-nextest`, `cargo-deny` y `cargo-audit`: **instalados y en verde** en H0;
- `parity/run_parity.sh` real: pendiente (H2/H3), hace fallar `just check`;
- `cargo-criterion` (`just bench`): pendiente, no forma parte de `just check`.

No se considera "arreglado" saltarse la puerta: se implementa lo que falta.

### 5.4 Comandos sueltos útiles

```bash
just fmt
just lint
just test
just deny
just parity
just bench
cargo fuzz run <objetivo> -- -max_total_time=300
cargo +nightly miri test
cargo llvm-cov --workspace
cargo flamegraph --bin hl-bin
```

---

## 6. Hitos de la hoja de ruta

Criterio de "hecho": verificable con comandos o evidencia, no una impresión.

- [x] **H0. Estructura y gobierno.**
  `AGENTS.md`, `WORKFLOW.md`, `justfile`, `.gitignore`, hooks,
  `scripts/check-env.sh`, workspace de 9 crates que compila
  (`cargo check --workspace`), entorno comprobado y tag
  `checkpoint/h0-estructura-inicial`.

- [x] **H1. Base de referencia C/C++.**
  Xash3D FWGS + hlsdk-portable compilan y se juega `c1a0` con los assets del
  usuario. *Hecho en Linux x86_64; el build MSVC x86 de paridad queda para H2.*
  Evidencia: `docs/fase1.md`.

- [ ] **H2. Línea base del original.**
  Formato de trazas documentado (`traces/FORMAT.md`), escenarios deterministas
  (`parity/escenarios/`) y trazas capturadas del Half-Life original de Steam y
  del build MSVC x86.

- [ ] **H3. Diferencias medidas y catalogadas.**
  Cada divergencia clasificada como bug / mecánica / desconocido, con tolerancia
  justificada; las diferencias no intencionadas se ajustan hacia el original.

- [ ] **H4. `hl-formats` en Rust.**
  BSP v30, WAD3, MDL, SPR, PAK y WAV cargan todos los archivos del juego sin
  errores, con tests y fuzzing.

- [ ] **H5. `hl-math` + `hl-physics` en Rust.**
  `pm_shared` y colisiones por hulls con paridad exacta o tolerancia justificada
  en **todos** los escenarios de movimiento (incluidos bhop, ladders y duck).

- [ ] **H6. `hl-engine` en Rust.**
  Bucle de simulación, VFS, consola/cvars, entrada y sonido funcionando con la
  lógica de juego todavía en C vía FFI.

- [ ] **H7. `hl-game` en Rust.**
  Entidades, armas, NPC, triggers y guardado/carga con paridad verificada.

- [ ] **H8. `hl-render` en Rust.**
  Aspecto del original: paleta, lightmaps, filtrado, mezcla, sprites y modelos.

- [ ] **H9. Binario único 100 % Rust.**
  `hl-bin` enlaza todo estáticamente, sin FFI ni DLL de juego externas, arranque
  directo, sin intros ni Steam. Primera partida completa hasta el final sin
  crashes.

- [ ] **H10. Bugs no mecánicos y rendimiento.**
  Correcciones de crashes/UB/desbordamientos/carreras/seguridad con tests de
  regresión; optimizaciones medidas sin cambio de salida.

- [ ] **H11. Multijugador (futuro, opcional).**
  Solo si single-player está verificado. Fuera del alcance de la primera versión.

---

## 7. Cierre de sesión

Al terminar cada sesión:

1. **Dejar el árbol limpio**: commit, o rama `wip/<tema>` con el trabajo a medias.
2. **Ejecutar** `just check` si el estado lo permite; si no, ejecutar las puertas
   disponibles y anotar las que faltan.
3. **Actualizar** `docs/progreso.md`:
   - módulo trabajado y estado;
   - % o escenarios de paridad;
   - deuda técnica y avisos;
   - próximo paso.
4. **Actualizar** `docs/decisiones.md` si se tomó alguna decisión.
5. **Entregar informe corto**:
   - qué se hizo (con evidencia);
   - estado (verde/rojo/amarillo);
   - qué falla o no se pudo verificar;
   - qué sigue;
   - qué decisión necesita el usuario;
   - si hay commits listos para subir (sin push).

### 7.1 Plantilla de informe

```markdown
## Sesión 2026-12-09

**Hecho:** ...
**Estado:** verde / rojo / amarillo
**Evidencia:** `cargo check --workspace` OK; `just env` OK; ...
**Falla / sin verificar:** ...
**Siguiente:** ...
**Decisión necesaria:** ...
**Commits listos para subir:** sí/no (el usuario hace push)
```

---

## 8. Referencia rápida

```bash
# Entorno
just env
just fetch

# Desarrollo
just fmt
just lint
just test
just build
just run

# Puerta completa
just check

# Checkpoint
just checkpoint h1-base-jugable

# Estado
git status
git log --oneline --graph --decorate -10
git tag -l "checkpoint/*"
```

### 8.1 Problemas frecuentes

| Síntoma | Causa probable | Solución |
|---|---|---|
| `just test` → "no such subcommand" | falta `cargo-nextest` | `cargo install cargo-nextest --locked` |
| `just deny` falla al leer `deny.toml` | esquema de `cargo-deny` cambió | revisar config y actualizar (marcar `VERIFICAR`) |
| `bash: script.sh: No such file` en Windows | bash de WSL no resuelve ruta | ejecutar desde WSL o usar ruta `/mnt/c/...` |
| assets no encontrados | `HL_ASSETS_DIR` mal o sin `config.local.toml` | `just env` y revisar la ruta |
| clippy falla por warnings existentes | deuda previa | arreglar o justificar; no silenciar |
| `cargo check` recompila todo | toolchain o target cambiado | normal tras `rustup update` |

---

## 9. Enlaces internos

- Reglas y comportamiento: [`AGENTS.md`](AGENTS.md)
- Decisiones: [`docs/decisiones.md`](docs/decisiones.md)
- Estado: [`docs/progreso.md`](docs/progreso.md)
- Fase 1: [`docs/fase1.md`](docs/fase1.md)
- Licencias: [`LICENSES.md`](LICENSES.md)
- Vendor fijado: [`docs/vendor-pins.md`](docs/vendor-pins.md)
