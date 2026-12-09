# rust/ — legado de Fase 1

Este directorio contenía la estructura **prevista** del workspace durante la
Fase 1. Ya no se usa: el workspace Cargo vive en la **raíz del repositorio**
(`Cargo.toml` + `crates/`), según ADR-009 en `docs/decisiones.md`.

No añadir código aquí. Para la estructura real:

- `Cargo.toml` de la raíz;
- `crates/hl-{formats,math,physics,net,game,engine,render,ffi,bin}/`;
- reglas en `AGENTS.md`, proceso en `WORKFLOW.md`.
