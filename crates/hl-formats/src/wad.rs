//! Parser de WAD3 (Half-Life) y de sus texturas mip.
//!
//! Formato tomado de `common/wadfile.h` de Xash3D FWGS:
//!
//! - cabecera: firma `WAD3`, número de lumps y desplazamiento de la tabla;
//! - tabla: `dlumpinfo_t` de 32 bytes por lump;
//! - `TYP_MIPTEX` (67): `mip_t` de 40 bytes + cuatro niveles + paleta opcional.
//!
//! Los desplazamientos de los niveles de mip son **relativos al inicio de
//! `mip_t`**, igual que en `img_wad.c` de Xash3D.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Firma de un WAD3 little-endian (`"WAD3"`).
pub const ID_WAD3: u32 = u32::from_le_bytes(*b"WAD3");

/// Longitud en bytes de un `dlumpinfo_t`.
const LUMP_INFO_SIZE: usize = 32;

/// Longitud en bytes de un `mip_t`.
const MIP_HEADER_SIZE: usize = 40;

/// Tipo de lump: textura con mips.
pub const TYP_MIPTEX: i8 = 67;
/// Tipo de lump: paleta de 768 bytes.
pub const TYP_PALETTE: i8 = 64;
/// Tipo de lump: imagen de menú/HUD sin mips.
pub const TYP_GFXPIC: i8 = 66;

/// Entrada de la tabla de lumps de un WAD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WadLump {
    /// Nombre del lump (máximo 15 caracteres, sin NUL).
    pub name: String,
    /// Tipo `TYP_*`.
    pub kind: i8,
    pub attribs: i8,
    /// Desplazamiento del dato dentro del WAD.
    pub file_pos: usize,
    /// Tamaño en disco.
    pub disk_size: usize,
    /// Tamaño sin comprimir (igual a `disk_size` en WAD3).
    pub size: usize,
}

/// Un nivel de mip de una textura.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    /// Índices de la paleta, un byte por píxel.
    pub pixels: Vec<u8>,
}

/// Textura mip completa (`mip_t` + niveles).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Niveles presentes (normalmente cuatro).
    pub levels: Vec<MipLevel>,
}

/// WAD3 cargado en memoria.
#[derive(Clone, Debug)]
pub struct Wad {
    data: Vec<u8>,
    lumps: Vec<WadLump>,
}

impl Wad {
    /// Parsea cabecera y tabla de lumps.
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
                "WAD con número de lumps o tabla negativos",
            ));
        }

        let numlumps = numlumps as usize;
        let info_table = info_table as usize;
        let table_len = numlumps
            .checked_mul(LUMP_INFO_SIZE)
            .ok_or(FormatError::InvalidData("tabla de lumps desborda"))?;
        let end = info_table
            .checked_add(table_len)
            .ok_or(FormatError::InvalidData("tabla de lumps desborda"))?;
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
                    "lump WAD con desplazamiento o tamaño negativos",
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

    /// Tabla de lumps.
    #[inline]
    pub fn lumps(&self) -> &[WadLump] {
        &self.lumps
    }

    /// Bytes completos del WAD.
    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Busca un lump por nombre. Devuelve el primero que coincide.
    pub fn find(&self, name: &str) -> Option<&WadLump> {
        self.lumps.iter().find(|lump| lump.name == name)
    }

    /// Bytes de un lump.
    pub fn lump_data(&self, lump: &WadLump) -> &[u8] {
        &self.data[lump.file_pos..lump.file_pos + lump.disk_size]
    }

    /// Paleta de un lump `TYP_PALETTE` (768 bytes = 256 colores RGB).
    pub fn palette(&self, lump: &WadLump) -> Result<Vec<[u8; 3]>> {
        if lump.kind != TYP_PALETTE {
            return Err(FormatError::InvalidData(
                "el lump no es una paleta (TYP_PALETTE)",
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

    /// Parsea una textura `TYP_MIPTEX`.
    pub fn miptex(&self, lump: &WadLump) -> Result<MipTexture> {
        if lump.kind != TYP_MIPTEX {
            return Err(FormatError::InvalidData(
                "el lump no es una textura (TYP_MIPTEX)",
            ));
        }

        let data = self.lump_data(lump);
        let mut reader = Reader::new(data);
        let name = reader.fixed_name(16)?;
        let width = reader.u32()?;
        let height = reader.u32()?;
        let offsets = [reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?];

        if width == 0 || height == 0 {
            return Err(FormatError::InvalidData("textura con ancho o alto cero"));
        }
        // Los assets oficiales incluyen texturas de 320x160 (`C2A1_W1` en
        // `halflife.wad`). El límite alto es solo una cota de cordura contra
        // ficheros corruptos.
        if width > 2048 || height > 2048 {
            return Err(FormatError::InvalidData(
                "textura mayor de 2048x2048 (no es GoldSrc)",
            ));
        }

        let mut levels = Vec::with_capacity(4);
        for (level, offset) in offsets.iter().enumerate() {
            let offset = *offset as usize;
            let size = level_size(width, height, level);
            let end = offset
                .checked_add(size)
                .ok_or(FormatError::InvalidData("nivel de mip desborda"))?;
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

/// Tamaño de un nivel de mip en píxeles.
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

    /// Construye un WAD3 con los lumps indicados.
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
        // Paleta opcional después de los mips: 2 bytes de cuenta + 768.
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

        let wad = Wad::parse(wad_bytes).expect("WAD válido");
        assert_eq!(wad.lumps().len(), 2);
        assert_eq!(wad.lumps()[1].name, "stone");
        assert_eq!(wad.lumps()[1].kind, TYP_MIPTEX);

        let lump = wad.find("stone").expect("lump stone");
        let mip = wad.miptex(lump).expect("textura válida");
        assert_eq!(mip.name, "stone");
        assert_eq!(mip.width, 4);
        assert_eq!(mip.height, 4);
        assert_eq!(mip.levels.len(), 4);
        assert_eq!(mip.levels[0].pixels.len(), 16);
        assert_eq!(mip.levels[3].width, 1);
        assert_eq!(mip.levels[3].pixels, vec![4]);

        let palette = wad
            .palette(wad.find("palette").expect("paleta"))
            .expect("paleta válida");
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
        let wad = Wad::parse(wad_bytes).expect("WAD válido");
        let lump = wad.find("stone").expect("lump");
        assert!(wad.palette(lump).is_err());
    }
}
