# WORKFLOW.md — how work is done in goldrust

> This document describes the **process**: start a session, plan, implement,
> verify, commit, tag and close. The permanent rules (assets, licences,
> mechanics, Git, safety) are in [`AGENTS.md`](AGENTS.md). Technical context and
> current state are in [`WORKSPACE.md`](WORKSPACE.md). Those files are not
> duplicated here.
>
> Repository: `C:\Users\Ander\Documents\GIT\goldrust`
> (WSL: `/mnt/c/Users/Ander/Documents/GIT/goldrust`).
> Last review: 2026-12-09.

---

## 0. Before a session

```bash
cd /mnt/c/Users/Ander/Documents/GIT/goldrust   # WSL
# or: cd 'C:\Users\Ander\Documents\GIT\goldrust'   # Git Bash

git status
git branch --show-current
git log --oneline -5
git tag -l "checkpoint/*"
bash scripts/check-env.sh        # or: just env
```

Check:

- [ ] Correct branch (`main`, `feat/...`, `fix/...`).
- [ ] Clean tree, or known local changes.
- [ ] Environment green, or the missing pieces are known and explained.
- [ ] `WORKSPACE.md` §1 and the latest `docs/progreso.md` entry are read.

If the tree contains changes you did not make, do not discard them. Inspect
them, or ask before touching them.

---

## 1. General work cycle

1. **Sync references.** `just fetch` updates `vendor/` and regenerates
   [`docs/vendor-pins.md`](docs/vendor-pins.md). The user provides assets via
   `HL_ASSETS_DIR` or `config.local.toml`; the agent never downloads them.
2. **Prepare the repository** only if needed. See §2.
3. **Plan one extended engineering work package** (§1.1). Pick a coherent
   subsystem slice with its integration, tests and documentation — not a
   single function. Create `feat/<module>-<description>` or
   `fix/<area>-<description>`.
4. **Understand the behaviour.** Read the permitted reference sources
   (Xash3D, hlsdk-portable, the Half-Life SDK, ReHLDS). Use REA/Ghidra on the
   local original binary only to understand and verify. Never copy
   pseudocode.
5. **Write tests first or with the code**: unit tests, property tests
   (`proptest`) and parity tests against oracle traces. For parsers, test with
   the user's real files and with `cargo fuzz`.
6. **Implement in Rust** (stable, edition 2024). Use FFI only while the rest
   of the system is still C.
7. **Verify** with the relevant part of `just check` and the module tests. If
   something fails, fix it or revert it. Do not commit work labelled "done".
8. **Commit atomically** (§3) and tag a checkpoint when a milestone closes
   (§4).
9. **Record**: update `docs/progreso.md` (unit, state, parity, technical
   debt) and `docs/decisiones.md` for any decision.
10. **Merge** the branch to `main` only with the quality gate green. Use
    `git merge --no-ff` to keep the history of each unit.

### 1.1 Extended Engineering Work Packages

A **work package** is the unit of a session. It is a related set of
implementation tasks that must be finished *together*, because finishing only
one of them leaves the subsystem unusable. The size test is not "how many
functions", but "can this be used, tested and reported as one whole?".

A package has:

1. a written scope: what exists, what is missing, what is explicitly out;
2. the reference sources that define the behaviour, read before coding;
3. the implementation, integrated with its neighbours (the new code must be
   reachable from a real caller, not only from its own test);
4. unit tests plus the real-asset or real-map tests the subsystem needs;
5. the parity status: `passed`, `failed`, `blocked` or `not run`, stated per
   scenario;
6. documentation: `WORKSPACE.md` state, `docs/progreso.md`, and an ADR for
   every decision;
7. the full gate for the package (`just check` or the applicable subset);
8. atomic commits that together form the package.

Example package (the one used for H5 player physics):

| Step | Deliverable |
|---|---|
| 1 | Read `pm_shared.c`, `pm_trace.c`, `mod_bmodel.c`; list the order and the gaps |
| 2 | Ladder detection and `PM_LadderMove` |
| 3 | Duck state, hull switch and the ceiling test |
| 4 | Entity and brush-model collision in the trace source |
| 5 | The complete ordered player step |
| 6 | Touch and step side effects inside the crate boundary |
| 7 | Real-map tests, including the bug the package finds |
| 8 | Trace format, runner, comparator, scenarios |
| 9 | Documentation, gate, commits |

Rules for a package:

- **Do not return after the first subtask.** If the caller, the tests or the
  docs are still missing, the package is not done.
- **Do not return to report a passing unit test.** Report the integrated
  behaviour and what was actually run.
- **Use the budget.** Several build/test/debug cycles per package are normal.
- **Review after the first green run.** Look for wrong assumptions, edge cases
  and neighbouring behaviour before closing.
- **Blocked is a valid result**, but it must be precise: name the missing
  dependency, the command that fails and what was still verified. Never mark a
  blocked step as done.
- A session may end early only for a real limit (context, execution time,
  missing credential or asset). Then write a checkpoint: what is done, what is
  half-done, the exact next command, and commit the working state.

A package that cannot be finished in one session is split in advance, and each
part still ends integrated and verified for the behaviour it claims.

---

## 2. Repository and first start

### 2.1 Existing repository (current case)

The repository already has history. **Do not** run `git init` again.

```bash
git submodule update --init --recursive      # or: just fetch
git config core.hooksPath .githooks          # enable the local hooks
```

`core.hooksPath` is local configuration and is not committed. Every new clone
must run it once.

### 2.2 If the repository were created from scratch (reference)

```bash
git init -b main
# complete .gitignore before the first add
git add .
git commit -m "chore: initial project structure, AGENTS.md and WORKSPACE.md"
```

The user creates the GitHub repository and links it:

```bash
git remote add origin <repository-url>
git push -u origin main
```

> **The agent commits and pushes every work message** (AGENTS.md §2.9). It
> pushes only the current branch to its upstream, with a normal
> `git push` and no force.

### 2.3 Assets

```bash
# WSL
export HL_ASSETS_DIR=/mnt/c/Users/Ander/Documents/GIT/goldrust/assets

# Git Bash on Windows
export HL_ASSETS_DIR="C:/Users/Ander/Documents/GIT/goldrust/assets"
```

Or use `config.local.toml` (already present, ignored). Verify:

```bash
bash scripts/check-env.sh
git check-ignore -v assets/valve config.local.toml
```

---

## 3. Branches and commits

### 3.1 Branches

| Prefix | Use | Example |
|---|---|---|
| `feat/` | new feature or module | `feat/hl-formats-mdl` |
| `fix/` | bug fix | `fix/hl-physics-overflow` |
| `test/` | tests or parity only | `test/parity-bhop` |
| `docs/` | documentation | `docs/adr-render` |
| `wip/` | experiment that may break | `wip/ffi-experiment` |
| `rescue/` | safety branch before a destructive action | `rescue/20261209-1830` |

`main` must always be green. Risky work goes on `wip/...`.

### 3.2 Commit policy

- **Small and atomic**: one logical change per commit. A work package (§1.1)
  is several such commits, not one large one.
- The tree compiles and the tests pass in every commit.
- Format: **Conventional Commits**. Messages are written in English from now
  on; older history is in Spanish and is left unchanged.

```text
feat(hl-formats): add MDL studio v10 header parser
fix(hl-physics): avoid overflow in check_velocity
test(parity): chained bunny-hop scenario
perf(hl-render): remove per-frame copy without changing output
refactor(hl-engine): separate VFS from the console
docs(adr): choose glow for the renderer
chore(workspace): add empty hl-net crate
```

The body is optional and states the reason and the evidence (tests, traces).
**Never** include decompiler pseudocode or assets.

Before a risky step, **commit first**. For experiments, use a `wip/` branch.
Every commit that changes behaviour includes or updates its parity test.

### 3.3 Hooks

```bash
git config core.hooksPath .githooks
```

- `.githooks/pre-commit`:
  - rejects ignored files that were forced into the index (assets, binaries,
    `config.local.toml`);
  - if a `.rs` file is staged, runs `cargo fmt --all -- --check` and
    `cargo clippy --workspace --all-targets -- -D warnings`.
- `.githooks/pre-push`:
  - runs `cargo fmt --check`, clippy and the tests (`nextest` when installed);
  - runs the parity suite when `parity/escenarios/` has content. A `failed`
    scenario blocks the push. A `blocked` scenario (no oracle trace yet) prints
    a warning and lets the push continue: the suite ran, it did not pass, and
    the report must say so.

The hooks are a safety net. They do not replace `just check`.

---

## 4. Checkpoints and rollback

A **checkpoint** is an annotated tag on a stable, verified state. It lets you
return to a good point without rewriting history.

### 4.1 Create and list

```bash
git tag -a checkpoint/phase1-base-builds -m "C base builds and starts Half-Life"
# or with the project helper:
just checkpoint phase1-base-builds

git tag -l "checkpoint/*"
git show --stat checkpoint/phase1-base-builds
```

### 4.2 Inspect changes

```bash
git log --oneline --follow -- crates/hl-physics/src/lib.rs
git diff checkpoint/h0-estructura-inicial -- crates/hl-physics/src/lib.rs
```

Existing tags keep their original names. Do not rename them.

### 4.3 Restore a few files only

```bash
git restore --source=checkpoint/h0-estructura-inicial -- \
  crates/hl-physics/src/lib.rs crates/hl-physics/src/collision.rs

git restore --source=<hash> -- path/to/file.rs
```

### 4.4 Undo commits

```bash
git revert <hash>                     # keeps history
git stash push -m "description" -- path/to/file.rs
git stash list
git stash pop
```

### 4.5 Return the whole project to a checkpoint (destructive)

Only with **explicit user confirmation**:

```bash
git switch -c "rescue/$(date +%Y%m%d-%H%M)"
git switch main
git reset --hard checkpoint/NAME      # DESTRUCTIVE
```

Rules:

- `git reset --hard`, `git clean -fd`, deleting branches or tags and
  `git push --force` need explicit confirmation.
- Prefer `revert` and `restore` to rewriting history.
- Create a rescue branch or tag before any destructive operation.
- The agent pushes normally after each work message and never force-pushes.

### 4.6 Find the commit that broke something

```bash
git bisect start
git bisect bad
git bisect good checkpoint/h0-estructura-inicial
git bisect run cargo test --workspace
git bisect reset
```

---

## 5. Quality gates

### 5.1 Checks by change type

| Change type | Required | Recommended |
|---|---|---|
| Any change | `just fmt-check`, `just lint` | — |
| Rust logic | `just test` | `cargo llvm-cov` |
| Parsers and formats | `just test` + `cargo fuzz run <target> -- -max_total_time=300` | corpus in `fuzz/corpus/` |
| `unsafe` | `just test` + `cargo +nightly miri test` | manual `// SAFETY:` review |
| Dependencies | `just deny` | `cargo udeps` |
| Engine or game behaviour | `just parity` | `just bench` with no regression |
| Performance | `just bench` + `cargo flamegraph` | compare before and after |
| Release or checkpoint | full `just check` | manual play test |

### 5.2 Acceptance criteria

- **Parity**: no divergence outside the tolerance declared per field. A change
  that improves speed but changes output is rejected.
- **Tests**: all green; no test disabled or hidden.
- **Lint**: `-D warnings`, with no unjustified exception.
- **Dependencies**: no untriaged advisory, no incompatible licence.
- **Game**: the reference build still starts and plays the test map.

### 5.3 Tool state on this tree

`just check` **fails on purpose** at the parity step:

- `cargo-nextest`, `cargo-deny` and `cargo-audit` are installed and green;
- `parity/run_parity.sh` is a deliberate failure until H2/H3;
- `cargo-criterion` (`just bench`) is not installed and is not part of
  `just check`.

Do not "fix" the gate by skipping it. Implement what is missing.

### 5.4 Useful individual commands

```bash
just fmt
just lint
just test
just deny
just parity
just bench
cargo fuzz run <target> -- -max_total_time=300
cargo +nightly miri test
cargo llvm-cov --workspace
cargo flamegraph --bin hl-bin
```

---

## 6. Roadmap milestones

"Done" means verifiable by command or evidence, not an impression. The
technical dependencies behind these milestones are in
[`WORKSPACE.md`](WORKSPACE.md) §13.

- [x] **H0. Structure and governance.**
  `AGENTS.md`, `WORKSPACE.md`, `WORKFLOW.md`, `justfile`, `.gitignore`, hooks,
  `scripts/check-env.sh`, a 9-crate workspace that compiles, and the tag
  `checkpoint/h0-estructura-inicial`.

- [x] **H1. Playable C/C++ reference base.**
  Xash3D FWGS + hlsdk-portable build and play `c1a0` with the user's assets.
  *Done on Linux x86_64; the MSVC x86 parity build remains for H2.*
  Evidence: [`docs/fase1.md`](docs/fase1.md).

- [ ] **H2. Oracle baseline.**
  Trace format in `traces/FORMAT.md`, deterministic scenarios in
  `parity/escenarios/`, traces captured from the Steam original and from the
  MSVC x86 build.

- [ ] **H3. Measured and catalogued differences.**
  Every divergence classified as bug, mechanic or unknown, with a justified
  tolerance. Unintended differences are corrected towards the original.

- [ ] **H4. `hl-formats` in Rust.**
  BSP v30, WAD3, MDL, SPR, PAK and WAV load every game file without error,
  with unit tests and fuzzing.

- [ ] **H5. `hl-math` + `hl-physics` in Rust.**
  `pm_shared` and hull collision with exact parity, or a justified tolerance,
  in every movement scenario (including bhop, ladders and duck).

- [ ] **H6. `hl-engine` in Rust.**
  Simulation loop, VFS, console/cvars, input and sound, with game logic still
  in C through FFI.

- [ ] **H7. `hl-game` in Rust.**
  Entities, weapons, NPCs, triggers and save/load with verified parity.

- [ ] **H8. `hl-render` in Rust.**
  Original look: palette, lightmaps, filtering, blending, sprites and models.

- [ ] **H9. Single 100 % Rust binary.**
  `hl-bin` links everything statically, with no FFI and no external game DLL,
  starts directly, and plays the campaign without crashes.

- [ ] **H10. Non-mechanic bugs and performance.**
  Fixes for crashes, UB, overflow, races and security with regression tests;
  measured optimisations with no output change.

- [ ] **H11. Multiplayer (optional, future).**
  Only after single-player is verified. Out of scope for the first release.

---

## 7. Closing a session

1. **Leave the tree clean**: commit, or a `wip/<topic>` branch with the
   unfinished work.
2. **Run** `just check` if the state allows it; otherwise run the available
   gates and record the missing ones.
3. **Update** `docs/progreso.md`:
   - module worked on and state;
   - parity percentage or scenarios;
   - technical debt and warnings;
   - next step.
4. **Update** `docs/decisiones.md` for any decision, and `WORKSPACE.md` §1,
   §6, §9 or §10 when the state changed.
5. **Deliver a short report**:
   - what was done, with evidence;
   - state (green/red/yellow);
   - what failed or could not be verified;
   - what comes next;
   - which decision the user must make;
   - the commit hash and the push result (remote and branch).

### 7.1 Report template

```markdown
## Session 2026-12-09

**Done:** ...
**State:** green / red / yellow
**Evidence:** `cargo check --workspace` OK; `just env` OK; ...
**Failed / not verified:** ...
**Next:** ...
**Decision needed:** ...
**Commit / push:** `<hash>` on `<remote>/<branch>`, pushed / failed
```

---

## 8. Quick reference

```bash
# Environment
just env
just fetch

# Development
just fmt
just lint
just test
just build
just run

# Full gate
just check

# Checkpoint
just checkpoint h1-playable-base

# State
git status
git log --oneline --graph --decorate -10
git tag -l "checkpoint/*"
```

### 8.1 Common problems

| Symptom | Likely cause | Fix |
|---|---|---|
| `just test` → "no such subcommand" | `cargo-nextest` missing | `cargo install cargo-nextest --locked` |
| `just deny` fails reading `deny.toml` | `cargo-deny` schema changed | review the config and update it; mark `VERIFY` |
| `bash: script.sh: No such file` on Windows | WSL bash cannot resolve the path | run from WSL or use `/mnt/c/...` |
| assets not found | wrong `HL_ASSETS_DIR` or no `config.local.toml` | `just env` and check the path |
| clippy fails on existing warnings | previous debt | fix or justify; never silence |
| `cargo check` rebuilds everything | toolchain or target changed | expected after `rustup update` |
| `just parity` exits 1 | harness not implemented | expected until H2/H3 |

### 8.2 Windows shell notes

- `just` uses `cmd.exe` on Windows and calls the `.sh` scripts through
  `bash` (Git Bash or WSL). Keep the scripts POSIX-compatible.
- In Git Bash, `C:\Users\me` must be written `C:/Users/me`; a backslash is an
  escape.
- Git Bash converts arguments that start with `/` into Windows paths. Use
  `MSYS2_ARG_CONV_EXCL='*'` for native tools with slash switches.

---

## 9. Internal links

- Rules: [`AGENTS.md`](AGENTS.md)
- Technical context and state: [`WORKSPACE.md`](WORKSPACE.md)
- Decisions: [`docs/decisiones.md`](docs/decisiones.md)
- Progress: [`docs/progreso.md`](docs/progreso.md)
- Phase 1: [`docs/fase1.md`](docs/fase1.md)
- Licences: [`LICENSES.md`](LICENSES.md)
- Vendor pins: [`docs/vendor-pins.md`](docs/vendor-pins.md)
