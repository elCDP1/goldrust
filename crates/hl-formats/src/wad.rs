//! WAD3 (Half-Life) parser and its mip textures.
//!
//! Format from Xash3D FWGS `common/wadfile.h`:
//!
//! - header: `WAD3` signature, lump count and table offset;
//! - table: 32-byte `dlumpinfo_t` per lump;
//! - `TYP_MIPTEX` (67): 40-byte `mip_t` + four levels + optional palette.
//!
//! Mip level offsets are **relative to the start of `mip_t`**, as in Xash3D
//! `img_wad.c`.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Little-endian WAD3 signature (`"WAD3"`).
pub const ID_WAD3: u32 = u32::from_le_bytes(*b"WAD3");

/// Byte length of one `dlumpinfo_t`.
const LUMP_INFO_SIZE: usize = 32;

/// Byte length of one `mip_t`.
const MIP_HEADER_SIZE: usize = 40;

/// Lump type: texture with mips.
pub const TYP_MIPTEX: i8 = 67;
/// Lump type: 768-byte palette.
pub const TYP_PALETTE: i8 = 64;
/// Lump type: menu/HUD image without mips.
pub const TYP_GFXPIC: i8 = 66;

/// WAD lump table entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WadLump {
    /// Lump name (at most 15 characters, no NUL).
    pub name: String,
    /// `TYP_*` type.
    pub kind: i8,
    pub attribs: i8,
    /// Offset of the data inside the WAD.
    pub file_pos: usize,
    /// Size on disk.
    pub disk_size: usize,
    /// Uncompressed size (equal to `disk_size` in WAD3).
    pub size: usize,
}

/// One mip level of a texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    /// Palette indices, one byte per pixel.
    pub pixels: Vec<u8>,
}

/// Complete mip texture (`mip_t` + levels).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Present levels (normally four).
    pub levels: Vec<MipLevel>,
}

/// WAD3 loaded in memory.
#[derive(Clone, Debug)]
pub struct Wad {
    data: Vec<u8>,
    lumps: Vec<WadLump>,
}

impl Wad {
    /// Parses the header and the lump table.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let ident = reader.u32()?;
        if ident != ID_WAD3 {
            return Err(FormatError::BadMagic {
                expected: "WAD3",
                found: ident.to_le_bytes(),
            });
        }

        let numlumps = reader.i32()?;
        let info_table = reader.i32()?;
        if numlumps < 0 || info_table < 0 {
            return Err(FormatError::InvalidData(
                "WAD with a negative lump count or table offset",
            ));
        }

        let numlumps = numlumps as usize;
        let info_table = info_table as usize;
        let table_len = numlumps
            .checked_mul(LUMP_INFO_SIZE)
            .ok_or(FormatError::InvalidData("lump table overflows"))?;
        let end = info_table
            .checked_add(table_len)
            .ok_or(FormatError::InvalidData("lump table overflows"))?;
        if end > data.len() {
            return Err(FormatError::BadOffset {
                offset: info_table,
                size: table_len,
                len: data.len(),
            });
        }

        let mut reader = Reader::new(&data);
        reader.seek(info_table)?;

        let mut lumps = Vec::with_capacity(numlumps);
        for _ in 0..numlumps {
            let file_pos = reader.i32()?;
            let disk_size = reader.i32()?;
            let size = reader.i32()?;
            let kind = reader.i8()?;
            let attribs = reader.i8()?;
            let _pad0 = reader.i8()?;
            let _pad1 = reader.i8()?;
            let name = reader.fixed_name(16)?;

            if file_pos < 0 || disk_size < 0 || size < 0 {
                return Err(FormatError::InvalidData(
                    "WAD lump with a negative offset or size",
                ));
            }
            let file_pos = file_pos as usize;
            let disk_size = disk_size as usize;
            let size = size as usize;
            if file_pos
                .checked_add(disk_size)
                .is_none_or(|lump_end| lump_end > data.len())
            {
                return Err(FormatError::BadOffset {
                    offset: file_pos,
                    size: disk_size,
                    len: data.len(),
                });
            }

            lumps.push(WadLump {
                name,
                kind,
                attribs,
                file_pos,
                disk_size,
                size,
            });
        }

        Ok(Self { data, lumps })
    }

    /// Lump table.
    #[inline]
    pub fn lumps(&self) -> &[WadLump] {
        &self.lumps
    }

    /// Full WAD bytes.
    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Finds a lump by name. Returns the first match.
    pub fn find(&self, name: &str) -> Option<&WadLump> {
        self.lumps.iter().find(|lump| lump.name == name)
    }

    /// Bytes of a lump.
    pub fn lump_data(&self, lump: &WadLump) -> &[u8] {
        &self.data[lump.file_pos..lump.file_pos + lump.disk_size]
    }

    /// Palette of a `TYP_PALETTE` lump (768 bytes = 256 RGB colours).
    pub fn palette(&self, lump: &WadLump) -> Result<Vec<[u8; 3]>> {
        if lump.kind != TYP_PALETTE {
            return Err(FormatError::InvalidData(
                "lump is not a palette (TYP_PALETTE)",
            ));
        }
        let data = self.lump_data(lump);
        if data.len() < 768 {
            return Err(FormatError::Truncated {
                offset: lump.file_pos,
                needed: 768,
                available: data.len(),
            });
        }

        let mut out = Vec::with_capacity(256);
        for color in data[..768].chunks_exact(3) {
            out.push([color[0], color[1], color[2]]);
        }
        Ok(out)
    }

    /// Parses a `TYP_MIPTEX` texture.
    pub fn miptex(&self, lump: &WadLump) -> Result<MipTexture> {
        if lump.kind != TYP_MIPTEX {
            return Err(FormatError::InvalidData(
                "lump is not a texture (TYP_MIPTEX)",
            ));
        }

        let data = self.lump_data(lump);
        let mut reader = Reader::new(data);
        let name = reader.fixed_name(16)?;
        let width = reader.u32()?;
        let height = reader.u32()?;
        let offsets = [reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?];

        if width == 0 || height == 0 {
            return Err(FormatError::InvalidData(
                "texture with zero width or height",
            ));
        }
        // Official assets include 320x160 textures (`C2A1_W1` in
        // `halflife.wad`). The upper bound is only a sanity limit against
        // corrupt files.
        if width > 2048 || height > 2048 {
            return Err(FormatError::InvalidData(
                "texture larger than 2048x2048 (not GoldSrc)",
            ));
        }

        let mut levels = Vec::with_capacity(4);
        for (level, offset) in offsets.iter().enumerate() {
            let offset = *offset as usize;
            let size = level_size(width, height, level);
            let end = offset
                .checked_add(size)
                .ok_or(FormatError::InvalidData("mip level overflows"))?;
            if offset < MIP_HEADER_SIZE || end > data.len() {
                return Err(FormatError::BadOffset {
                    offset,
                    size,
                    len: data.len(),
                });
            }

            levels.push(MipLevel {
                width: (width >> level).max(1),
                height: (height >> level).max(1),
                pixels: data[offset..end].to_vec(),
            });
        }

        Ok(MipTexture {
            name,
            width,
            height,
            levels,
        })
    }
}

/// Size of one mip level in pixels.
#[inline]
fn level_size(width: u32, height: u32, level: usize) -> usize {
    let shift = level as u32;
    let w = (width >> shift).max(1) as usize;
    let h = (height >> shift).max(1) as usize;
    w * h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a WAD3 with the given lumps.
    fn build_wad(entries: &[(&str, i8, Vec<u8>)]) -> Vec<u8> {
        let header_len = 12;
        let mut data = Vec::new();
        data.extend_from_slice(&ID_WAD3.to_le_bytes());
        data.extend_from_slice(&(entries.len() as i32).to_le_bytes());

        let mut offset = header_len;
        let mut positions = Vec::new();
        for (_, _, content) in entries {
            positions.push((offset, content.len()));
            offset += content.len();
        }

        data.extend_from_slice(&(offset as i32).to_le_bytes());
        for (_, _, content) in entries {
            data.extend_from_slice(content);
        }
        for (index, (name, kind, _content)) in entries.iter().enumerate() {
            let (pos, len) = positions[index];
            data.extend_from_slice(&(pos as i32).to_le_bytes());
            data.extend_from_slice(&(len as i32).to_le_bytes());
            data.extend_from_slice(&(len as i32).to_le_bytes());
            data.push(*kind as u8);
            data.push(0);
            data.push(0);
            data.push(0);
            let mut fixed = [0u8; 16];
            let name_bytes = name.as_bytes();
            let copy_len = name_bytes.len().min(15);
            fixed[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
            data.extend_from_slice(&fixed);
        }
        data
    }

    fn mip_texture(name: &str) -> Vec<u8> {
        let mut mip = Vec::new();
        let mut fixed = [0u8; 16];
        fixed[..name.len()].copy_from_slice(name.as_bytes());
        mip.extend_from_slice(&fixed);
        mip.extend_from_slice(&4u32.to_le_bytes());
        mip.extend_from_slice(&4u32.to_le_bytes());
        mip.extend_from_slice(&40u32.to_le_bytes());
        mip.extend_from_slice(&56u32.to_le_bytes());
        mip.extend_from_slice(&60u32.to_le_bytes());
        mip.extend_from_slice(&61u32.to_le_bytes());
        mip.extend(std::iter::repeat_n(1u8, 16));
        mip.extend(std::iter::repeat_n(2u8, 4));
        mip.extend(std::iter::repeat_n(3u8, 1));
        mip.extend(std::iter::repeat_n(4u8, 1));
        // Optional palette after the mips: 2-byte count + 768 bytes.
        mip.extend_from_slice(&256u16.to_le_bytes());
        mip.extend(std::iter::repeat_n(0xAAu8, 768));
        mip
    }

    fn palette_lump() -> Vec<u8> {
        let mut palette = Vec::new();
        for i in 0..256u16 {
            palette.push((i & 0xff) as u8);
            palette.push(0x10);
            palette.push(0x20);
        }
        assert_eq!(palette.len(), 768);
        palette
    }

    #[test]
    fn parses_wad_and_miptex() {
        let wad_bytes = build_wad(&[
            ("palette", TYP_PALETTE, palette_lump()),
            ("stone", TYP_MIPTEX, mip_texture("stone")),
        ]);

        let wad = Wad::parse(wad_bytes).expect("valid WAD");
        assert_eq!(wad.lumps().len(), 2);
        assert_eq!(wad.lumps()[1].name, "stone");
        assert_eq!(wad.lumps()[1].kind, TYP_MIPTEX);

        let lump = wad.find("stone").expect("stone lump");
        let mip = wad.miptex(lump).expect("valid texture");
        assert_eq!(mip.name, "stone");
        assert_eq!(mip.width, 4);
        assert_eq!(mip.height, 4);
        assert_eq!(mip.levels.len(), 4);
        assert_eq!(mip.levels[0].pixels.len(), 16);
        assert_eq!(mip.levels[3].width, 1);
        assert_eq!(mip.levels[3].pixels, vec![4]);

        let palette = wad
            .palette(wad.find("palette").expect("palette"))
            .expect("valid palette");
        assert_eq!(palette.len(), 256);
        assert_eq!(palette[0], [0, 0x10, 0x20]);
        assert_eq!(palette[255], [0xff, 0x10, 0x20]);
    }

    #[test]
    fn rejects_bad_magic_and_truncated_table() {
        let mut data = build_wad(&[]);
        data[0] = b'2';
        assert!(matches!(
            Wad::parse(data),
            Err(FormatError::BadMagic { .. })
        ));

        let data = build_wad(&[("stone", TYP_MIPTEX, mip_texture("stone"))]);
        let truncated = data[..20].to_vec();
        assert!(Wad::parse(truncated).is_err());
    }

    #[test]
    fn rejects_lump_outside_file() {
        let content_len = mip_texture("stone").len();
        let mut data = build_wad(&[("stone", TYP_MIPTEX, mip_texture("stone"))]);
        let table_offset = 12 + content_len;
        data[table_offset..table_offset + 4].copy_from_slice(&999_999i32.to_le_bytes());
        assert!(Wad::parse(data).is_err());
    }

    #[test]
    fn rejects_wrong_lump_kind() {
        let wad_bytes = build_wad(&[("stone", TYP_MIPTEX, mip_texture("stone"))]);
        let wad = Wad::parse(wad_bytes).expect("valid WAD");
        let lump = wad.find("stone").expect("lump");
        assert!(wad.palette(lump).is_err());
    }
}
