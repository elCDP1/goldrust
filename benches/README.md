# benches/

Benchmarks de `criterion` para los módulos con requisito de rendimiento
(principalmente `hl-physics` y `hl-render`). Se crean a partir de H5.

```bash
just bench
cargo flamegraph --bin hl-bin
```

Criterio: ninguna optimización se acepta si cambia el resultado observable o
introduce una regresión de paridad (ver `WORKFLOW.md` §5).
