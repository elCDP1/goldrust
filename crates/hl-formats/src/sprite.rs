//! Parser de sprites `.spr` de GoldSrc (versiones 1 y 2).
//!
//! Estructuras tomadas de `engine/sprite.h` y del recorrido de
//! `Mod_SpriteLoadTextures` de Xash3D FWGS:
//!
//! - cabecera de 36 bytes (v1) o 40 bytes (v2);
//! - en v2, `u16 numcolors` y `numcolors * 3` bytes de paleta;
//! - por cada frame: `u32 tipo`; si es 0, un frame; si es 1/2, un grupo
//!   (`u32 numframes`, `numframes * f32` de intervalo y los frames).
//!
//! Cada frame es `origin[2] i32`, `ancho i32`, `alto i32` y `ancho * alto`
//! índices de paleta. El tamaño de píxel es 1 byte en las versiones soportadas.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Firma little-endian `"IDSP"`.
pub const ID_SPRITE: u32 = u32::from_le_bytes(*b"IDSP");

/// Versión de sprite de Quake.
pub const SPRITE_VERSION_Q1: i32 = 1;
/// Versión de sprite de Half-Life.
pub const SPRITE_VERSION_HL: i32 = 2;

/// Cabecera de sprite ya normalizada para las dos versiones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpriteHeader {
    pub version: i32,
    /// Alineación de cámara (`SPR_*`).
    pub sprite_type: u32,
    /// Modo de dibujo (`SPR_NORMAL`, `SPR_ADDITIVE`, ...); 0 en v1.
    pub tex_format: u32,
    pub bounding_radius: f32,
    pub width: i32,
    pub height: i32,
    pub num_frames: i32,
    pub beam_length: f32,
    /// Culling de caras; 0 en v1.
    pub face_cull: u32,
    pub sync_type: u32,
}

/// Frame de sprite con sus píxeles indexados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFrameImage {
    pub origin: [i32; 2],
    pub width: i32,
    pub height: i32,
    /// `width * height` índices de paleta.
    pub pixels: Vec<u8>,
}

/// Frame de la lista principal: suelto o grupo animado.
#[derive(Clone, Debug, PartialEq)]
pub enum SpriteFrame {
    Single(SpriteFrameImage),
    Group {
        intervals: Vec<f32>,
        frames: Vec<SpriteFrameImage>,
    },
}

/// Sprite cargado en memoria.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub header: SpriteHeader,
    /// Paleta RGB (0 a 256 colores; vacía en v1, que usa `id.pal`).
    pub palette: Vec<[u8; 3]>,
    pub frames: Vec<SpriteFrame>,
}

impl Sprite {
    /// Parsea un `.spr` completo.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let ident = reader.u32()?;
        if ident != ID_SPRITE {
            return Err(FormatError::BadMagic {
                expected: "IDSP",
                found: ident.to_le_bytes(),
            });
        }

        let version = reader.i32()?;
        let header = match version {
            SPRITE_VERSION_HL => SpriteHeader {
                version,
                sprite_type: reader.u32()?,
                tex_format: reader.u32()?,
                // En disco el radio es un `float` en GoldSrc v2 (comprobado con
                // `glow01.spr` y `bubble.spr` de los assets). Xash3D lo lee
                // como entero y usa su patrón de bits, pero el valor real es
                // el float.
                bounding_radius: reader.f32()?,
                width: reader.i32()?,
                height: reader.i32()?,
                num_frames: reader.i32()?,
                // La cabecera v2 no guarda `beamlength` (solo la v1).
                beam_length: 0.0,
                face_cull: reader.u32()?,
                sync_type: reader.u32()?,
            },
            SPRITE_VERSION_Q1 => SpriteHeader {
                version,
                sprite_type: reader.u32()?,
                tex_format: 0,
                bounding_radius: reader.f32()?,
                width: reader.i32()?,
                height: reader.i32()?,
                num_frames: reader.i32()?,
                beam_length: reader.f32()?,
                face_cull: 0,
                sync_type: reader.u32()?,
            },
            other => {
                return Err(FormatError::BadVersion {
                    expected: SPRITE_VERSION_HL,
                    found: other,
                });
            }
        };

        if header.num_frames < 0 {
            return Err(FormatError::InvalidData("número de frames negativo"));
        }
        if header.num_frames > 10_000 {
            return Err(FormatError::InvalidData("número de frames absurdo"));
        }
        let num_frames = header.num_frames as usize;

        let palette = if version == SPRITE_VERSION_HL {
            let colors = reader.u16()? as usize;
            if colors > 256 {
                return Err(FormatError::InvalidData(
                    "paleta de sprite con más de 256 colores",
                ));
            }
            let bytes = reader.bytes(colors * 3)?;
            bytes
                .chunks_exact(3)
                .map(|color| [color[0], color[1], color[2]])
                .collect()
        } else {
            Vec::new()
        };

        let mut frames = Vec::with_capacity(num_frames);
        for _ in 0..num_frames {
            let frame_type = reader.u32()?;
            match frame_type {
                0 => frames.push(SpriteFrame::Single(read_frame(&mut reader)?)),
                1 | 2 => {
                    let group_frames = reader.u32()?;
                    if group_frames > 10_000 {
                        return Err(FormatError::InvalidData(
                            "grupo de frames con tamaño absurdo",
                        ));
                    }
                    let group_frames = group_frames as usize;

                    let mut intervals = Vec::with_capacity(group_frames);
                    for _ in 0..group_frames {
                        intervals.push(reader.f32()?);
                    }

                    let mut images = Vec::with_capacity(group_frames);
                    for _ in 0..group_frames {
                        images.push(read_frame(&mut reader)?);
                    }

                    frames.push(SpriteFrame::Group {
                        intervals,
                        frames: images,
                    });
                }
                other => {
                    return Err(FormatError::InvalidData(match other {
                        3 => "tipo de frame 3 (Xash3D extendido) no soportado",
                        _ => "tipo de frame desconocido",
                    }));
                }
            }
        }

        Ok(Self {
            header,
            palette,
            frames,
        })
    }
}

fn read_frame(reader: &mut Reader<'_>) -> Result<SpriteFrameImage> {
    let origin = [reader.i32()?, reader.i32()?];
    let width = reader.i32()?;
    let height = reader.i32()?;
    if width < 0 || height < 0 {
        return Err(FormatError::InvalidData("frame con tamaño negativo"));
    }
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(FormatError::InvalidData("frame desborda"))?;

    Ok(SpriteFrameImage {
        origin,
        width,
        height,
        pixels: reader.bytes(count)?.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sprite(version: i32, frames: &[u8], palette: Option<&[[u8; 3]]>) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&ID_SPRITE.to_le_bytes());
        data.extend_from_slice(&version.to_le_bytes());
        data.extend_from_slice(&2u32.to_le_bytes());
        if version == SPRITE_VERSION_HL {
            data.extend_from_slice(&0u32.to_le_bytes());
            data.extend_from_slice(&16.0f32.to_le_bytes());
        } else {
            data.extend_from_slice(&16.0f32.to_le_bytes());
        }
        data.extend_from_slice(&16i32.to_le_bytes());
        data.extend_from_slice(&16i32.to_le_bytes());
        data.extend_from_slice(&1i32.to_le_bytes());
        if version == SPRITE_VERSION_HL {
            data.extend_from_slice(&0u32.to_le_bytes());
        } else {
            data.extend_from_slice(&0.0f32.to_le_bytes());
        }
        data.extend_from_slice(&0u32.to_le_bytes());

        if let Some(palette) = palette {
            data.extend_from_slice(&(palette.len() as u16).to_le_bytes());
            for color in palette {
                data.extend_from_slice(color);
            }
        }
        data.extend_from_slice(frames);
        data
    }

    fn frame_image(width: i32, height: i32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&(-8i32).to_le_bytes());
        data.extend_from_slice(&(-8i32).to_le_bytes());
        data.extend_from_slice(&width.to_le_bytes());
        data.extend_from_slice(&height.to_le_bytes());
        data.extend(std::iter::repeat_n(3u8, (width * height) as usize));
        data
    }

    fn single_frame(width: i32, height: i32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend(frame_image(width, height));
        data
    }

    #[test]
    fn parses_hl_sprite_with_palette() {
        let palette = [[1u8, 2, 3], [4, 5, 6]];
        let data = build_sprite(SPRITE_VERSION_HL, &single_frame(4, 2), Some(&palette));
        let sprite = Sprite::parse(data).expect("sprite válido");

        assert_eq!(sprite.header.version, SPRITE_VERSION_HL);
        assert_eq!(sprite.header.width, 16);
        assert_eq!(sprite.header.tex_format, 0);
        assert_eq!(sprite.palette, palette);
        assert_eq!(sprite.frames.len(), 1);

        let SpriteFrame::Single(frame) = &sprite.frames[0] else {
            panic!("se esperaba un frame suelto");
        };
        assert_eq!(frame.origin, [-8, -8]);
        assert_eq!(frame.pixels.len(), 8);
    }

    #[test]
    fn parses_q1_sprite_without_palette() {
        let data = build_sprite(SPRITE_VERSION_Q1, &single_frame(2, 2), None);
        let sprite = Sprite::parse(data).expect("sprite válido");
        assert_eq!(sprite.header.version, SPRITE_VERSION_Q1);
        assert!(sprite.palette.is_empty());
        assert_eq!(sprite.frames.len(), 1);
    }

    #[test]
    fn parses_group_frame_with_intervals() {
        let mut frames = Vec::new();
        frames.extend_from_slice(&1u32.to_le_bytes()); // FRAME_GROUP
        frames.extend_from_slice(&2u32.to_le_bytes()); // dos frames
        frames.extend_from_slice(&0.1f32.to_le_bytes());
        frames.extend_from_slice(&0.2f32.to_le_bytes());
        frames.extend(frame_image(1, 1));
        frames.extend(frame_image(2, 2));

        let data = build_sprite(SPRITE_VERSION_HL, &frames, Some(&[[0, 0, 0]]));
        let sprite = Sprite::parse(data).expect("sprite válido");

        let SpriteFrame::Group { intervals, frames } = &sprite.frames[0] else {
            panic!("se esperaba un grupo");
        };
        assert_eq!(intervals, &[0.1, 0.2]);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].pixels.len(), 4);
    }

    #[test]
    fn rejects_bad_magic_version_and_truncation() {
        let mut data = build_sprite(SPRITE_VERSION_HL, &single_frame(1, 1), None);
        data[0] = b'X';
        assert!(matches!(
            Sprite::parse(data),
            Err(FormatError::BadMagic { .. })
        ));

        let mut data = build_sprite(SPRITE_VERSION_HL, &single_frame(1, 1), None);
        data[4..8].copy_from_slice(&7i32.to_le_bytes());
        assert!(matches!(
            Sprite::parse(data),
            Err(FormatError::BadVersion { found: 7, .. })
        ));

        let data = build_sprite(SPRITE_VERSION_HL, &single_frame(2, 2), None);
        assert!(Sprite::parse(data[..data.len() - 1].to_vec()).is_err());
    }
}
