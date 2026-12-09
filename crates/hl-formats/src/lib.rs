//! Parsers de los formatos de GoldSrc (Half-Life 1).
//!
//! Cada parser valida cabecera, tamaños y desplazamientos, y devuelve
//! [`FormatError`] en vez de entrar en pánico. Las descripciones del formato
//! vienen de los headers de Xash3D FWGS (`common/bspfile.h`, `common/wadfile.h`,
//! `engine/sprite.h`) y del Half-Life SDK.
//!
//! Estado (H4):
//!
//! | Formato | Estado |
//! |---|---|
//! | BSP v30 | cabecera, 15 lumps y tablas tipadas |
//! | WAD3 | tabla de lumps, mip textures y paletas |
//! | PAK | directorio y lectura de entradas |
//! | SPR | versiones 1 y 2, frames sueltos y grupos |
//! | WAV | RIFF, `fmt `, `data` y bucles `cue ` |
//! | MDL / DEM | pendientes |
//!
//! La verificación contra los assets del usuario está en
//! `tests/assets_smoke.rs`; se salta si no hay `assets/` (nunca se descargan).

#![deny(unsafe_op_in_unsafe_fn)]

pub mod bsp;
pub mod error;
pub mod pak;
pub mod reader;
pub mod sprite;
pub mod wad;
pub mod wav;

pub use error::{FormatError, Result};
