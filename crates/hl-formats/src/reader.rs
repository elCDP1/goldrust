//! Lector binario little-endian con comprobaciones de límites.
//!
//! GoldSrc guarda todos los formatos en little-endian, sin alineación: se leen
//! campos de uno en uno, igual que el motor.

use crate::error::{FormatError, Result};

/// Cursor sobre un trozo de bytes.
#[derive(Clone, Copy, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Crea un lector al principio de `data`.
    #[inline]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Posición actual dentro del trozo.
    #[inline]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Bytes que quedan por leer.
    #[inline]
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// `true` si no queda nada por leer.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Mueve el cursor a `pos` (absoluta dentro del trozo).
    pub fn seek(&mut self, pos: usize) -> Result<()> {
        if pos > self.data.len() {
            return Err(FormatError::BadOffset {
                offset: pos,
                size: 0,
                len: self.data.len(),
            });
        }
        self.pos = pos;
        Ok(())
    }

    /// Salta `count` bytes.
    pub fn skip(&mut self, count: usize) -> Result<()> {
        self.bytes(count).map(|_| ())
    }

    /// Devuelve los siguientes `count` bytes y avanza.
    pub fn bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        let available = self.remaining();
        if count > available {
            return Err(FormatError::Truncated {
                offset: self.pos,
                needed: count,
                available,
            });
        }
        let start = self.pos;
        self.pos += count;
        Ok(&self.data[start..self.pos])
    }

    /// Lee un `u8`.
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }

    /// Lee un `i8`.
    pub fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    /// Lee un `u16` little-endian.
    pub fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Lee un `i16` little-endian.
    pub fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }

    /// Lee un `u32` little-endian.
    pub fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Lee un `i32` little-endian.
    pub fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    /// Lee un `f32` IEEE-754 little-endian.
    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// Lee `count` `f32`.
    pub fn f32_array<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = self.f32()?;
        }
        Ok(out)
    }

    /// Lee `count` `i32`.
    pub fn i32_array<const N: usize>(&mut self) -> Result<[i32; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.i32()?;
        }
        Ok(out)
    }

    /// Lee `count` `i16`.
    pub fn i16_array<const N: usize>(&mut self) -> Result<[i16; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.i16()?;
        }
        Ok(out)
    }

    /// Lee `count` `u16`.
    pub fn u16_array<const N: usize>(&mut self) -> Result<[u16; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.u16()?;
        }
        Ok(out)
    }

    /// Lee un nombre de longitud fija y lo corta en el primer NUL.
    ///
    /// Los nombres de GoldSrc son ASCII; si aparece algún byte no ASCII se
    /// sustituye por `U+FFFD` en vez de fallar, para no rechazar assets raros.
    pub fn fixed_name(&mut self, len: usize) -> Result<String> {
        let raw = self.bytes(len)?;
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        Ok(String::from_utf8_lossy(&raw[..end]).into_owned())
    }

    /// Devuelve la firma de cuatro bytes sin avanzar.
    pub fn peek_magic(&self) -> [u8; 4] {
        let mut out = [0u8; 4];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = self.data.get(self.pos + i).copied().unwrap_or(0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_values() {
        let data = [0x01, 0x02, 0x00, 0x00, 0x00, 0x80, 0x3f];
        let mut reader = Reader::new(&data);

        assert_eq!(reader.u8().expect("u8"), 0x01);
        assert_eq!(reader.u16().expect("u16"), 2);
        assert_eq!(reader.f32().expect("f32"), 1.0);
        assert!(reader.is_empty());
    }

    #[test]
    fn truncated_read_reports_offsets() {
        let data = [0x01, 0x02];
        let mut reader = Reader::new(&data);

        assert_eq!(reader.bytes(2).expect("bytes"), &[0x01, 0x02]);
        assert_eq!(
            reader.u16(),
            Err(FormatError::Truncated {
                offset: 2,
                needed: 2,
                available: 0,
            })
        );
    }

    #[test]
    fn fixed_name_stops_at_nul_and_keeps_non_ascii() {
        let data = b"HLSTONE\0abcdefgh";
        let mut reader = Reader::new(data);
        assert_eq!(reader.fixed_name(16).expect("nombre"), "HLSTONE");
        assert_eq!(reader.remaining(), 0);

        let mut reader = Reader::new(&[0xff, 0xfe, 0x00]);
        assert_eq!(reader.fixed_name(3).expect("nombre"), "\u{fffd}\u{fffd}");
    }

    #[test]
    fn seek_outside_is_an_error() {
        let data = [0u8; 4];
        let mut reader = Reader::new(&data);
        assert!(reader.seek(5).is_err());
        reader.seek(4).expect("fin exacto");
        assert!(reader.is_empty());
    }
}
