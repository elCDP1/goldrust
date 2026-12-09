# rust/

Workspace Cargo del proyecto nuevo (Fase 4). Estructura prevista:

```
crates/
  hl-formats/    BSP v30, WAD3, MDL (Studio), SPR, PAK, DEM, WAV, TGA/BMP
  hl-math/       vec3, matrices, ángulos (semántica float exacta)
  hl-physics/    port de pm_shared + colisiones por hulls
  hl-net/        protocolo, deltas, compresión, netchan
  hl-game/       entidades, armas, NPC
  hl-engine-ffi/ capa C ABI (cbindgen/bindgen) durante la transición
  hl-render/     renderizado (última fase, sin cambios visuales)
fuzz/            cargo-fuzz sobre los parsers
benches/         criterion
```

Estado: pendiente (Fase 4). No se crea aún para no fijar APIs prematuras.
