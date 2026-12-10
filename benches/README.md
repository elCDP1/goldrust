# benches/

`criterion` benchmarks for modules with a performance requirement (mainly
`hl-physics` and `hl-render`). Created from H5 onwards.

```bash
just bench
cargo flamegraph --bin hl-bin
```

Rule: an optimisation is rejected if it changes observable output or causes a
parity regression (see `CONTRIBUTING.md`).
