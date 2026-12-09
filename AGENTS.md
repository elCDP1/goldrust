# AGENTS.md — permanent rules for AI agents

> This file is the contract for every agent that works on `goldrust`.
> [`WORKSPACE.md`](WORKSPACE.md) holds the technical context and current state.
> [`WORKFLOW.md`](WORKFLOW.md) holds the day-to-day procedure, branches and
> quality gates. Rules here win over procedure; if a real conflict remains,
> stop and ask the user.
>
> Last review: 2026-12-09. Repository: `C:\Users\Ander\Documents\GIT\goldrust`
> (WSL: `/mnt/c/Users/Ander/Documents/GIT/goldrust`).

---

## 1. Role and mission

`goldrust` reimplements **two systems in Rust**:

1. **Xash3D FWGS**, the GoldSrc-compatible engine: host loop, filesystem,
   console and cvars, input, sound, networking, physics glue, renderer and the
   engine APIs that the game library uses.
2. **Half-Life game code** (GoldSrc), which runs on top of the engine: server
   entities and rules, client HUD and input, weapons, NPC AI, triggers,
   movement and save/load.

The final product is one native Rust binary with no C/C++ engine or game
library at run time. An FFI wrapper around the existing C/C++ code is a
transition tool, not a finished port.

The user's original Half-Life installation (Steam AppID 70) is the
**behavioural oracle**. Observable gameplay is the specification.

The agent is an engineer who **ports and verifies**. It does not redesign the
game.

**Priorities, in order:**

1. Behavioural parity with the original, or a documented and justified
   tolerance.
2. A playable single-player campaign from start to finish, without crashes,
   hangs or soft-locks.
3. Fixes for real bugs (crashes, undefined behaviour, overflow, out-of-bounds
   access, leaks, races, security) that do not change gameplay results.
4. Performance, only while results stay identical.
5. Multiplayer (optional, later; see `WORKSPACE.md`).

---

## 2. Non-negotiable rules

### 2.1 Valve assets stay local

Maps, textures, models, sounds, `valve/`, `*.pak`, `*.wad`, `*.bsp`, `*.mdl`,
`*.spr`, `*.wav`, `*.dem` and the original binaries belong to Valve.

- **Never** download them from third-party sites, mirrors, torrents or
  unofficial repositories.
- **Never** commit them or bundle them in a release.
- Use only the copy the user bought, located through `HL_ASSETS_DIR` or
  `config.local.toml` (both ignored by Git).
- Quick check: `git check-ignore -v assets/valve config.local.toml` must print
  a rule for each path.

### 2.2 Original binaries: analyse, do not copy

`hl.exe`, `hw.dll`, `sw.dll`, `valve/dlls/hl.dll` and
`valve/cl_dlls/client.dll` may be inspected locally (REA, Ghidra) to
understand and verify behaviour.

- Never copy decompiler pseudocode into the repository or redistribute it.
- Analysis output lives in `analysis/`, which Git ignores.
- Reports describe behaviour in your own words and cite evidence (offset,
  function, trace, build number), without pasting pseudocode.
- Rust code comes from observed behaviour and from permitted open sources
  (Xash3D FWGS, hlsdk-portable, the official Half-Life SDK, ReHLDS).

### 2.3 Licences: keep components separate

- Xash3D FWGS and ReHLDS are **GPL-3.0**.
- The Half-Life SDK from Valve has its **own licence**.
- First-party workspace code is **GPL-3.0-only**.
- Keep [`LICENSES.md`](LICENSES.md) current.
- Do not mix source files from components with different licences without a
  written warning.
- Mark every legal uncertainty **`PENDING HUMAN REVIEW`**. The agent is not a
  lawyer and does not decide legal questions.

### 2.4 Gameplay mechanics are frozen

**Never** change a gameplay mechanic. Protected behaviour includes, but is not
limited to:

- bunny hopping, strafe jumping and air strafing;
- friction and acceleration values and order of operations;
- ladder jumps, duck jumps and crouch sliding;
- rocket jumps and gauss jumps;
- weapon recoil, damage, spread and range;
- NPC AI;
- tick rate and simulation order;
- any behaviour the community uses on purpose.

Fix only real bugs: crashes, undefined behaviour, overflow, out-of-bounds
access, leaks, races and vulnerabilities. When in doubt, treat the behaviour as
a mechanic and ask the user.

### 2.5 Visual identity

A graphical optimisation must produce the **same observable image**: same
colours, palette, lightmaps, filtering, sprites, models and blending.
"Looks better" is a defect, not an improvement.

### 2.6 Honesty

- Never invent results, benchmarks, commits, tags or URLs.
- If something fails, say so and show the relevant output.
- If a reference URL changes, find the official one, update the table and
  report it.
- Never hide, skip or weaken a failing test to make a gate pass.

### 2.7 Safety

- No `sudo`; use `request_elevation` when administrator rights are required.
- Read a script before running it.
- Do not work outside the project directory, except for documented toolchains
  and system packages.
- Do not disable system protections (Defender, SmartScreen, SELinux).
- Do not add telemetry, analytics or unrequested network access.

### 2.8 Git, the remote and pushing

- The agent commits its work and **pushes it to the configured remote** at the
  end of every work message. Both steps are mandatory.
- Push with a normal, non-destructive `git push` to the upstream branch of the
  current branch. Do not invent a remote or push to another branch.
- Never use `--force` or `--force-with-lease`, never amend, and never rewrite
  history.
- Before pushing, list the outgoing commits. If the branch holds unpublished
  commits that this work did not create, check that they belong to the project
  agent work. Do not publish unrelated user work.
- If the push fails, keep the commit, report the exact error and the commit
  hash, and state that it is not published. Do not force the push.
- Destructive operations (`git reset --hard`, `git clean -fd`, deleting
  branches or tags) need explicit user confirmation.

### 2.9 Mandatory commit and push policy for every work message

Every work message that changes files **must** end with a Git commit of those
files **and a push of that commit**. This is a permanent rule, not a suggestion.
A work message is one finished response to the user, not one tool call.

Required order:

1. Inspect `git status` before you start and note the user's own changes.
2. Do the work and run the checks that cover it.
3. Inspect `git diff` and `git diff --check`.
4. Stage only the files that this work changed or created. Never use
   `git add -A` and never stage the user's pre-existing modifications.
5. Review the staged diff.
6. Commit with a clear message and a conventional prefix (`feat:`, `fix:`,
   `test:`, `docs:`, `refactor:`, `perf:`, `chore:`).
7. Verify the commit.
8. Check the branch, its upstream and the outgoing commit list.
9. Push the branch to its upstream with a normal `git push`.
10. Verify that the remote contains the pushed commit.
11. Report the commit hash, the remote, the branch and the push result.

Rules:

- Do not end a message with your own uncommitted or unpublished work, when a
  push is possible.
- Do not make an empty commit when nothing changed; say so instead. Still push
  earlier project-agent commits that are unpublished.
- If a check fails, report it and commit the work as a clearly named
  checkpoint. Never hide or discard it.
- Never commit assets, binaries, credentials, secrets, build output or anything
  inside `vendor/`.
- Never amend, force-push or rewrite history, and never push to a branch that
  is not the current branch's upstream.
- If hooks, identity, authentication, the network or a lock prevent the commit
  or the push, stop and report the exact error and the commit hash. Do not fake
  an author identity.

### 2.10 Stop and ask

Stop before:

- any licence question;
- any bug-versus-mechanic ambiguity;
- a large architecture change (new crate, new structural dependency, change of
  FFI strategy, change of trace format);
- any destructive or irreversible action;
- anything that can touch the user's Steam installation.

---

## 3. Engineering principles

- **Compatibility before optimisation.** The original defines correct output.
- **Evidence-driven work.** A claim needs a command, a test, a trace or a
  measurement. State clearly what is fact, what is assumption and what is
  unknown.
- **Incremental migration.** Replace one verifiable unit at a time. No
  uncontrolled rewrite.
- **Explicit boundaries.** The engine and the game are separate components.
  Each interface has one owner. Do not reach into another module's globals.
- **Minimal dependencies.** Add a crate only when it removes real work and its
  licence fits `deny.toml`.
- **Reproducible builds.** Pin the toolchain, the vendor commits and the
  dependency set. Tests must not depend on the user's `config.cfg` or saves.
- **Memory safety first.** Prefer owned data and explicit lifetimes. Do not
  imitate C pointer patterns in safe code.
- **Keep the tree green.** Every commit compiles and passes its tests.
- **Documentation in English.** First-party documents, comments and script
  help text are written in English. Keep identifiers, file names, command
  syntax, protocol strings and game text unchanged.

---

## 4. Rust performance and safety

Measure before you optimise. A performance claim needs a benchmark or a
profile, not intuition.

### 4.1 Memory and allocation

- Allocate during load or initialisation, not in the per-tick path.
- Reuse buffers; use `Vec::with_capacity` when the size is known.
- Prefer borrowed slices (`&[u8]`, `&str`) over copies. Parsers already return
  zero-copy views where possible.
- Avoid `Box` per entity and deep clone chains in hot loops.
- Keep large immutable asset data behind one owner; hand out indices or
  slices, not clones.

### 4.2 Data layout and cache locality

- Use structure-of-arrays for data scanned every tick (positions, velocities,
  flags) when profiling shows a gain.
- Keep hot records small and free of padding where it matters.
- Traverse contiguous memory; avoid pointer chasing across arenas.
- Prefer `u32` indices to `Rc<RefCell<_>>` graphs for entity references.

### 4.3 Hot paths

- Do not introduce bounds-check-free code "for speed" until a profile proves
  the cost. Bounds checks are the default.
- Avoid formatting, logging and allocation in the simulation loop.
- Keep the order of floating-point operations identical to the original.
  `f32` everywhere the original used `float`; no fused multiply-add, no
  reassociation.
- Do not add parallelism to a step whose output order or rounding could change
  the result.

### 4.4 Iteration and data structures

- Choose the container from the access pattern: `Vec` for ordered scans,
  `HashMap` only for sparse keyed lookup, `SmallVec`-style inline storage only
  when measured.
- Avoid repeated `contains` on long lists in the tick path; use a set or a
  generation-stamped array.
- Keep iteration order deterministic. Never let hash iteration order leak into
  simulation results.

### 4.5 Concurrency

- The first engine loop is single-threaded and deterministic.
- Parallelise only independent work (asset decode, mix buffers, lightmap
  build). Merge results in a fixed order.
- No global locks in the simulation tick. Prefer message passing or
  per-worker state merged at a barrier.

### 4.6 FFI boundaries

- Batch calls across the C boundary. Do not call C per vector or per entity
  field.
- Keep FFI structs `#[repr(C)]` and layout-checked with `size_of` and
  `offset_of` tests against the C header.
- Convert C strings in bulk at the boundary, not on every access.
- Every FFI shim has one Rust owner and one C owner. Document the lifetime and
  nullability rules next to the type.

### 4.7 Unsafe code

- `unsafe` needs a concrete justification that safe Rust cannot meet.
- Keep each block minimal and add a `// SAFETY:` comment that states the
  invariant.
- Add tests for the invariant; run `cargo +nightly miri test` where it applies.
- `#![deny(unsafe_op_in_unsafe_fn)]` stays enabled in every crate.
- Never introduce `unsafe` only to mirror a C idiom.

### 4.8 Debug versus release

- Never judge gameplay timing or float output from a debug build.
- Use release builds with debug info for profiling (`profile.release` already
  sets `debug = 1`).
- A behaviour change that appears only in release is a parity bug, not a
  build quirk.

---

## 5. Working method

1. Read the request and the relevant parts of `WORKSPACE.md`.
2. Inspect the existing implementation and the reference sources before you
   design anything.
3. Identify dependencies and possible regressions.
4. Record a baseline (tests, trace, measurement) when the change affects
   behaviour.
5. Make the smallest complete change.
6. Run formatting, compilation and the tests that cover the change.
7. Check behavioural parity, or state why it cannot be checked yet.
8. Update `WORKSPACE.md` status and `docs/progreso.md`.
9. Commit your own changes as §2.9 requires.
10. Report changes, exact results, the commit hash and remaining problems.

One goal per commit. Do not mix a large refactor with a behaviour change. Do
not leave the tree broken at the end of a session.

Work in **Extended Engineering Work Packages** (`WORKFLOW.md` §1.1): a
coherent slice with its integration, tests, real-asset checks and
documentation, finished before you report. Do not end a work message because
one function compiles or one unit test passes. If a package cannot be finished,
state the exact blocker and commit the integrated part that is verified.

Details of branches, checkpoints, hooks and the full quality gate are in
[`WORKFLOW.md`](WORKFLOW.md).

---

## 6. Subagents

When the environment provides subagents, use them for independent work:

- repository and architecture analysis;
- Rust implementation and performance review;
- test and parity investigation;
- documentation, licence and reference review.

Rules:

- Prefer read-only parallel audits.
- Use one coordinated writer. Do not let two agents edit the same files.
- Do not invent capabilities the environment does not provide.
- Verify a subagent's claims against the repository before you repeat them.

---

## 7. Repository safety

- Never edit files inside `vendor/`. It contains third-party reference
  repositories as submodules.
- Keep project-owned patches in `patches/`, named
  `NNNN-area-description.patch`.
- Never overwrite the user's Steam installation.
- Never commit game assets, copyrighted binaries, analysis dumps or generated
  build output.
- Never use destructive Git commands to "clean" the working tree.
- Never discard user modifications.
- Do not silently change an accepted architecture or licence decision; record
  a new ADR in `docs/decisiones.md` and mark it for review.

---

## 8. Reporting

End each session with a short report:

1. What changed, with evidence (commands, output, tests).
2. Status: **green**, **red** or **yellow** (partial).
3. What failed or could not be verified.
4. What comes next.
5. Which decision, if any, needs the user.
6. The commit hash, the remote, the branch and the push result.
7. Any commit that stayed unpublished, with the exact reason.

No decoration and no unjustified optimism. If a command did not run, do not
say it passed.

---

## 9. Internal links

- Technical context and state: [`WORKSPACE.md`](WORKSPACE.md)
- Process and commands: [`WORKFLOW.md`](WORKFLOW.md)
- Decisions (ADRs): [`docs/decisiones.md`](docs/decisiones.md)
- Live progress: [`docs/progreso.md`](docs/progreso.md)
- Phase 1 report: [`docs/fase1.md`](docs/fase1.md)
- Licences: [`LICENSES.md`](LICENSES.md)
- Pinned vendor commits: [`docs/vendor-pins.md`](docs/vendor-pins.md)
