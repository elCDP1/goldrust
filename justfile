# justfile — the project's "buttons".
#
# Usage: `just` lists the targets; `just <target>` runs one.
# On Windows this works with the `just.exe` installed by cargo; the .sh
# scripts run through bash (WSL or Git Bash). In WSL/Linux everything is
# native.
#
# Rule: no target runs `git push` or touches the remote.

set dotenv-load := false

# On Windows, just cannot find `sh`; use cmd. The .sh scripts are called
# explicitly with `bash` (WSL or Git Bash). Ignored in WSL/Linux.
set windows-shell := ["cmd.exe", "/d", "/c"]

# List the available targets.
default:
    @just --list

# Check the environment (toolchain, tools and the user's assets).
env:
    bash scripts/check-env.sh

# Sync vendor/ and record the exact commits in docs/vendor-pins.md.
fetch:
    bash scripts/fetch-vendor.sh

# Build the C/C++ reference base (Xash3D + hlsdk). Needs WSL/Linux.
build-ref:
    bash scripts/build-all.sh

# Build the whole Rust workspace in release mode.
build:
    cargo build --release --workspace

# Run the final binary. `hl-bin` reads HL_ASSETS_DIR or config.local.toml.
run:
    cargo run --release -p hl-bin --

# Format the code.
fmt:
    cargo fmt --all

# Check formatting without modifying files (hooks and CI).
fmt-check:
    cargo fmt --all -- --check

# Strict lint: warnings are errors.
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Tests. Requires cargo-nextest (`cargo install cargo-nextest`).
test:
    cargo nextest run --workspace --no-tests=pass

# Dependency and licence audit (cargo-deny + cargo-audit).
deny:
    cargo deny check
    cargo audit

# Parity suite against the reference traces.
parity:
    bash parity/run_parity.sh

# Check the oracle input injection without game data (needs gcc, python3).
oracle-selftest:
    bash scripts/oracle/selftest.sh

# Benchmarks.
bench:
    cargo criterion

# Full quality gate before a large commit or a checkpoint.
check: fmt-check lint test deny parity

# Create a local checkpoint tag. Usage: just checkpoint h0-initial-structure
checkpoint name:
    git tag -a "checkpoint/{{name}}" -m "Checkpoint {{name}}"
    @echo "Local tag created: checkpoint/{{name}} (nothing was pushed)"

# Repository and submodule state.
status:
    git status --short --branch
    git submodule status

# Remove Rust build artefacts.
clean:
    cargo clean
