//! Parser de archivos PAK de GoldSrc (`pak0.pak`).
//!
//! El PAK es el contenedor de Quake que Half-Life heredó: cabecera `PACK` con
//! el desplazamiento y la longitud del directorio, y entradas de 64 bytes
//! (`nombre[56]`, `filepos`, `filelen`).

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Firma little-endian de un PAK (`"PACK"`).
pub const ID_PAK: u32 = u32::from_le_bytes(*b"PACK");

/// Tamaño de una entrada del directorio.
const ENTRY_SIZE: usize = 64;

/// Entrada del directorio de un PAK.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PakEntry {
    /// Ruta interna, con `/` como separador.
    pub name: String,
    /// Desplazamiento del contenido dentro del PAK.
    pub offset: usize,
    /// Longitud del contenido.
    pub length: usize,
}

/// PAK cargado en memoria.
#[derive(Clone, Debug)]
pub struct Pak {
    data: Vec<u8>,
    entries: Vec<PakEntry>,
}

impl Pak {
    /// Parsea cabecera y directorio y valida cada entrada.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let ident = reader.u32()?;
        if ident != ID_PAK {
            return Err(FormatError::BadMagic {
                expected: "PACK",
                found: ident.to_le_bytes(),
            });
        }

        let dir_offset = reader.i32()?;
        let dir_length = reader.i32()?;
        if dir_offset < 0 || dir_length < 0 {
            return Err(FormatError::InvalidData(
                "PAK con directorio de desplazamiento o longitud negativos",
            ));
        }
        let dir_offset = dir_offset as usize;
        let dir_length = dir_length as usize;
        if dir_length % ENTRY_SIZE != 0 {
            return Err(FormatError::InvalidData(
                "directorio PAK con tamaño no múltiplo de 64",
            ));
        }
        let dir_end = dir_offset
            .checked_add(dir_length)
            .ok_or(FormatError::InvalidData("directorio PAK desborda"))?;
        if dir_end > data.len() {
            return Err(FormatError::BadOffset {
                offset: dir_offset,
                size: dir_length,
                len: data.len(),
            });
        }

        let mut reader = Reader::new(&data);
        reader.seek(dir_offset)?;

        let count = dir_length / ENTRY_SIZE;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let name = reader.fixed_name(56)?;
            let offset = reader.u32()? as usize;
            let length = reader.u32()? as usize;
            let end = offset
                .checked_add(length)
                .ok_or(FormatError::InvalidData("entrada PAK desborda"))?;
            if end > data.len() {
                return Err(FormatError::BadOffset {
                    offset,
                    size: length,
                    len: data.len(),
                });
            }
            entries.push(PakEntry {
                name,
                offset,
                length,
            });
        }

        Ok(Self { data, entries })
    }

    /// Entradas del directorio, en el orden del fichero.
    #[inline]
    pub fn entries(&self) -> &[PakEntry] {
        &self.entries
    }

    /// Busca una entrada por ruta interna (comparación exacta).
    pub fn entry(&self, name: &str) -> Option<&PakEntry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// Contenido de una entrada.
    pub fn read(&self, entry: &PakEntry) -> &[u8] {
        &self.data[entry.offset..entry.offset + entry.length]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_pak(files: &[(&str, &[u8])]) -> Vec<u8> {
        let header_len = 12;
        let mut data = Vec::new();
        data.extend_from_slice(&ID_PAK.to_le_bytes());

        let mut offset = header_len;
        let mut placed = Vec::new();
        for (name, content) in files {
            placed.push((*name, offset, content.len()));
            offset += content.len();
        }
        let dir_offset = offset;

        data.extend_from_slice(&(dir_offset as i32).to_le_bytes());
        data.extend_from_slice(&((files.len() * ENTRY_SIZE) as i32).to_le_bytes());
        for (_, content) in files {
            data.extend_from_slice(content);
        }
        for (name, pos, len) in placed {
            let mut fixed = [0u8; 56];
            let copy_len = name.len().min(55);
            fixed[..copy_len].copy_from_slice(&name.as_bytes()[..copy_len]);
            data.extend_from_slice(&fixed);
            data.extend_from_slice(&(pos as u32).to_le_bytes());
            data.extend_from_slice(&(len as u32).to_le_bytes());
        }
        data
    }

    #[test]
    fn reads_files_from_pak() {
        let pak_bytes = build_pak(&[
            ("maps/c1a0.bsp", b"bsp-data"),
            ("sound/player/pl_step1.wav", b"wav-data"),
        ]);
        let pak = Pak::parse(pak_bytes).expect("PAK válido");

        assert_eq!(pak.entries().len(), 2);
        let entry = pak.entry("maps/c1a0.bsp").expect("mapa");
        assert_eq!(pak.read(entry), b"bsp-data");
        assert_eq!(pak.entry("no/existe").map(|e| e.name.as_str()), None);
    }

    #[test]
    fn rejects_bad_magic_and_directory() {
        let mut data = build_pak(&[("a.txt", b"x")]);
        data[0] = b'X';
        assert!(matches!(
            Pak::parse(data),
            Err(FormatError::BadMagic { .. })
        ));

        let mut data = build_pak(&[("a.txt", b"x")]);
        let dir_offset = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        data[8..12].copy_from_slice(&(dir_offset as i32 + 1).to_le_bytes());
        assert!(Pak::parse(data).is_err());
    }

    #[test]
    fn rejects_file_outside_pak() {
        let mut data = build_pak(&[("a.txt", b"x")]);
        let dir_offset = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        // filepos de la primera entrada
        let pos = dir_offset + 56;
        data[pos..pos + 4].copy_from_slice(&0x00ff_ffffu32.to_le_bytes());
        assert!(Pak::parse(data).is_err());
    }
}
