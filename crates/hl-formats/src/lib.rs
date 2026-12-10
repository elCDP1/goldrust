//! Parsers for the GoldSrc (Half-Life 1) binary formats.
//!
//! Each parser validates the header, sizes and offsets, and returns
//! [`FormatError`] instead of panicking. Format descriptions come from the
//! Xash3D FWGS headers (`common/bspfile.h`, `common/wadfile.h`,
//! `engine/sprite.h`) and from the Half-Life SDK.
//!
//! State (H4):
//!
//! | Format | State |
//! |---|---|
//! | BSP v30 | header, 15 lumps and typed tables |
//! | WAD3 | lump table, mip textures and palettes |
//! | PAK | directory and entry reads |
//! | SPR | versions 1 and 2, single frames and groups |
//! | WAV | RIFF, `fmt `, `data` and `cue ` loops |
//! | MDL | studio version 10: bones, sequences, textures, meshes |
//! | DEM | HLDEMO and IDEM headers, directory, Xash3D record stream |
//! | Entity lump | key/value blocks in file order |
//!
//! Validation against the user's assets is in `tests/assets_smoke.rs`; it is
//! skipped when `assets/` is absent (nothing is downloaded).

#![deny(unsafe_op_in_unsafe_fn)]

pub mod bsp;
pub mod dem;
pub mod entity;
pub mod error;
pub mod mdl;
pub mod pak;
pub mod reader;
pub mod sprite;
pub mod wad;
pub mod wav;

pub use error::{FormatError, Result};
