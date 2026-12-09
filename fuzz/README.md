# fuzz/

Objetivos de `cargo fuzz` para los parsers de `hl-formats` (BSP v30, WAD3, MDL,
SPR, PAK, WAV, DEM). Se crean en H4, junto con cada parser.

```bash
cargo fuzz init            # una sola vez
cargo fuzz add bsp
cargo fuzz run bsp -- -max_total_time=300
```

El corpus generado vive en `fuzz/corpus/` (se versiona el corpus mínimo; los
artefactos grandes no).
