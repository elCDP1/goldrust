# justfile — los "botones" del proyecto.
#
# Uso: `just` lista los objetivos; `just <objetivo>` ejecuta uno.
# En Windows funciona con el `just.exe` instalado por cargo; los scripts .sh
# se ejecutan con bash (WSL o Git Bash). En WSL/Linux, todo nativo.
#
# Regla: ningún objetivo hace `git push` ni toca el remoto.

set dotenv-load := false

# En Windows, just no encuentra `sh`; usar cmd. Los scripts .sh se invocan
# explícitamente con `bash` (WSL o Git Bash). En WSL/Linux se ignora.
set windows-shell := ["cmd.exe", "/d", "/c"]

# Lista los objetivos disponibles.
default:
    @just --list

# Comprueba el entorno (toolchain, herramientas y assets del usuario).
env:
    bash scripts/check-env.sh

# Sincroniza vendor/ y anota los commits exactos en docs/vendor-pins.md.
fetch:
    bash scripts/fetch-vendor.sh

# Compila la base de referencia C/C++ (Xash3D + hlsdk). Requiere WSL/Linux.
build-ref:
    bash scripts/build-all.sh

# Compila todo el workspace Rust en release.
build:
    cargo build --release --workspace

# Lanza el binario final. `hl-bin` lee HL_ASSETS_DIR o config.local.toml.
run:
    cargo run --release -p hl-bin --

# Formatea el código.
fmt:
    cargo fmt --all

# Comprueba el formato sin modificar (para hooks y CI).
fmt-check:
    cargo fmt --all -- --check

# Lint estricto: warnings = error.
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Tests. Requiere cargo-nextest (ver AGENTS.md).
test:
    cargo nextest run --workspace --no-tests=pass

# Auditoría de dependencias y licencias (cargo-deny + cargo-audit).
deny:
    cargo deny check
    cargo audit

# Suite de paridad contra las trazas de referencia.
parity:
    bash parity/run_parity.sh

# Benchmarks.
bench:
    cargo criterion

# Puerta de calidad completa antes de un commit grande o un checkpoint.
check: fmt-check lint test deny parity

# Crea un tag de checkpoint local. Uso: just checkpoint h0-estructura-inicial
checkpoint name:
    git tag -a "checkpoint/{{name}}" -m "Checkpoint {{name}}"
    @echo "Tag local creado: checkpoint/{{name}} (no se ha hecho push)"

# Estado del repo y de los submódulos.
status:
    git status --short --branch
    git submodule status

# Limpia artefactos de compilación Rust.
clean:
    cargo clean
