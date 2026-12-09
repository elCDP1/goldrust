//! Little-endian binary reader with bounds checks.
//!
//! GoldSrc stores every format in little-endian with no alignment: fields are
//! read one by one, exactly as the engine does.

use crate::error::{FormatError, Result};

/// Cursor over a byte slice.
#[derive(Clone, Copy, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Creates a reader at the start of `data`.
    #[inline]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Current position inside the slice.
    #[inline]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Bytes left to read.
    #[inline]
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// `true` when nothing is left to read.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Moves the cursor to `pos` (absolute inside the slice).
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

    /// Skips `count` bytes.
    pub fn skip(&mut self, count: usize) -> Result<()> {
        self.bytes(count).map(|_| ())
    }

    /// Returns the next `count` bytes and advances.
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

    /// Reads a `u8`.
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }

    /// Reads an `i8`.
    pub fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    /// Reads a little-endian `u16`.
    pub fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Reads a little-endian `i16`.
    pub fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }

    /// Reads a little-endian `u32`.
    pub fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Reads a little-endian `i32`.
    pub fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    /// Reads a little-endian IEEE-754 `f32`.
    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// Reads `N` `f32` values.
    pub fn f32_array<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = self.f32()?;
        }
        Ok(out)
    }

    /// Reads `N` `i32` values.
    pub fn i32_array<const N: usize>(&mut self) -> Result<[i32; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.i32()?;
        }
        Ok(out)
    }

    /// Reads `N` `i16` values.
    pub fn i16_array<const N: usize>(&mut self) -> Result<[i16; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.i16()?;
        }
        Ok(out)
    }

    /// Reads `N` `u16` values.
    pub fn u16_array<const N: usize>(&mut self) -> Result<[u16; N]> {
        let mut out = [0; N];
        for value in &mut out {
            *value = self.u16()?;
        }
        Ok(out)
    }

    /// Reads a fixed-length name and cuts it at the first NUL.
    ///
    /// GoldSrc names are ASCII; a non-ASCII byte is replaced with `U+FFFD`
    /// instead of failing, so unusual assets are not rejected.
    pub fn fixed_name(&mut self, len: usize) -> Result<String> {
        let raw = self.bytes(len)?;
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        Ok(String::from_utf8_lossy(&raw[..end]).into_owned())
    }

    /// Returns the four-byte signature without advancing.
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
        assert_eq!(reader.fixed_name(16).expect("name"), "HLSTONE");
        assert_eq!(reader.remaining(), 0);

        let mut reader = Reader::new(&[0xff, 0xfe, 0x00]);
        assert_eq!(reader.fixed_name(3).expect("name"), "\u{fffd}\u{fffd}");
    }

    #[test]
    fn seek_outside_is_an_error() {
        let data = [0u8; 4];
        let mut reader = Reader::new(&data);
        assert!(reader.seek(5).is_err());
        reader.seek(4).expect("exact end");
        assert!(reader.is_empty());
    }
}
