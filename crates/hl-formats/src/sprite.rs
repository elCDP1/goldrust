//! GoldSrc `.spr` sprite parser (versions 1 and 2).
//!
//! Structures from `engine/sprite.h` and from the `Mod_SpriteLoadTextures`
//! path in Xash3D FWGS:
//!
//! - 36-byte header (v1) or 40-byte header (v2);
//! - in v2, `u16 numcolors` and `numcolors * 3` palette bytes;
//! - per frame: `u32 type`; 0 is a single frame, 1/2 is a group
//!   (`u32 numframes`, `numframes * f32` intervals and the frames).
//!
//! Each frame is `origin[2] i32`, `width i32`, `height i32` and
//! `width * height` palette indices. Pixel size is 1 byte in the supported
//! versions.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Little-endian signature `"IDSP"`.
pub const ID_SPRITE: u32 = u32::from_le_bytes(*b"IDSP");

/// Quake sprite version.
pub const SPRITE_VERSION_Q1: i32 = 1;
/// Half-Life sprite version.
pub const SPRITE_VERSION_HL: i32 = 2;

/// Sprite header, normalised for both versions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpriteHeader {
    pub version: i32,
    /// Camera alignment (`SPR_*`).
    pub sprite_type: u32,
    /// Draw mode (`SPR_NORMAL`, `SPR_ADDITIVE`, ...); 0 in v1.
    pub tex_format: u32,
    pub bounding_radius: f32,
    pub width: i32,
    pub height: i32,
    pub num_frames: i32,
    pub beam_length: f32,
    /// Face culling; 0 in v1.
    pub face_cull: u32,
    pub sync_type: u32,
}

/// Sprite frame with its indexed pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFrameImage {
    pub origin: [i32; 2],
    pub width: i32,
    pub height: i32,
    /// `width * height` palette indices.
    pub pixels: Vec<u8>,
}

/// Frame in the main list: a single image or an animated group.
#[derive(Clone, Debug, PartialEq)]
pub enum SpriteFrame {
    Single(SpriteFrameImage),
    Group {
        intervals: Vec<f32>,
        frames: Vec<SpriteFrameImage>,
    },
}

/// Sprite loaded in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub header: SpriteHeader,
    /// RGB palette (0 to 256 colours; empty in v1, which uses `id.pal`).
    pub palette: Vec<[u8; 3]>,
    pub frames: Vec<SpriteFrame>,
}

impl Sprite {
    /// Parses a complete `.spr`.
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
                // On disk the radius is a GoldSrc v2 `float` (checked with
                // `glow01.spr` and `bubble.spr` from the assets). Xash3D reads
                // it as an integer and uses its bit pattern, but the real
                // value is the float.
                bounding_radius: reader.f32()?,
                width: reader.i32()?,
                height: reader.i32()?,
                num_frames: reader.i32()?,
                // The v2 header does not store `beamlength` (only v1 does).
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
            return Err(FormatError::InvalidData("negative frame count"));
        }
        if header.num_frames > 10_000 {
            return Err(FormatError::InvalidData("absurd frame count"));
        }
        let num_frames = header.num_frames as usize;

        let palette = if version == SPRITE_VERSION_HL {
            let colors = reader.u16()? as usize;
            if colors > 256 {
                return Err(FormatError::InvalidData(
                    "sprite palette with more than 256 colours",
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
                        return Err(FormatError::InvalidData("frame group with an absurd size"));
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
                        3 => "frame type 3 (Xash3D extension) is not supported",
                        _ => "unknown frame type",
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
        return Err(FormatError::InvalidData("frame with a negative size"));
    }
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(FormatError::InvalidData("frame overflows"))?;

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
        let sprite = Sprite::parse(data).expect("valid sprite");

        assert_eq!(sprite.header.version, SPRITE_VERSION_HL);
        assert_eq!(sprite.header.width, 16);
        assert_eq!(sprite.header.tex_format, 0);
        assert_eq!(sprite.palette, palette);
        assert_eq!(sprite.frames.len(), 1);

        let SpriteFrame::Single(frame) = &sprite.frames[0] else {
            panic!("expected a single frame");
        };
        assert_eq!(frame.origin, [-8, -8]);
        assert_eq!(frame.pixels.len(), 8);
    }

    #[test]
    fn parses_q1_sprite_without_palette() {
        let data = build_sprite(SPRITE_VERSION_Q1, &single_frame(2, 2), None);
        let sprite = Sprite::parse(data).expect("valid sprite");
        assert_eq!(sprite.header.version, SPRITE_VERSION_Q1);
        assert!(sprite.palette.is_empty());
        assert_eq!(sprite.frames.len(), 1);
    }

    #[test]
    fn parses_group_frame_with_intervals() {
        let mut frames = Vec::new();
        frames.extend_from_slice(&1u32.to_le_bytes()); // FRAME_GROUP
        frames.extend_from_slice(&2u32.to_le_bytes()); // two frames
        frames.extend_from_slice(&0.1f32.to_le_bytes());
        frames.extend_from_slice(&0.2f32.to_le_bytes());
        frames.extend(frame_image(1, 1));
        frames.extend(frame_image(2, 2));

        let data = build_sprite(SPRITE_VERSION_HL, &frames, Some(&[[0, 0, 0]]));
        let sprite = Sprite::parse(data).expect("valid sprite");

        let SpriteFrame::Group { intervals, frames } = &sprite.frames[0] else {
            panic!("expected a group");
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
