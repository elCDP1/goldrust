# fuzz/

`cargo fuzz` targets for the `hl-formats` parsers (BSP v30, WAD3, MDL, SPR,
PAK, WAV, DEM). Created in H4, together with each parser.

```bash
cargo fuzz init            # once
cargo fuzz add bsp
cargo fuzz run bsp -- -max_total_time=300
```

The generated corpus lives in `fuzz/corpus/` (the minimal corpus is versioned;
large artefacts are not).
