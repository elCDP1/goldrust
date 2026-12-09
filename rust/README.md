# rust/ — Phase 1 legacy

This directory held the **planned** workspace structure during Phase 1. It is
no longer used: the Cargo workspace lives at the **repository root**
(`Cargo.toml` + `crates/`), per ADR-009 in `docs/decisiones.md`.

Do not add code here. For the real structure see:

- the root `Cargo.toml`;
- `crates/hl-{formats,math,physics,net,game,engine,render,ffi,bin}/`;
- rules in `AGENTS.md`, context in `WORKSPACE.md`, process in `WORKFLOW.md`.
