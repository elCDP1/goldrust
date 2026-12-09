//! Parser de sonidos WAV RIFF de GoldSrc.
//!
//! Se leen los chunks `fmt `, `data` y `cue ` (puntos de bucle). No se decodifica
//! el audio: se exponen formato, canales, frecuencia, bits y los bytes PCM tal
//! cual, que es lo que necesita el motor.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Etiqueta de formato PCM lineal.
pub const WAVE_FORMAT_PCM: u16 = 1;
/// Etiqueta de formato ADPCM de Microsoft.
pub const WAVE_FORMAT_ADPCM: u16 = 2;

/// Punto de bucle leído del chunk `cue `, en frames de muestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopPoints {
    pub start: u32,
    pub end: u32,
}

/// WAV cargado en memoria.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wav {
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub byte_rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    /// Bytes del chunk `data` (PCM o ADPCM, tal cual).
    pub data: Vec<u8>,
    /// Bucle si el fichero trae dos puntos `cue `.
    pub loop_points: Option<LoopPoints>,
}

impl Wav {
    /// Parsea un WAV RIFF.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let riff = reader.bytes(4)?;
        if riff != b"RIFF" {
            return Err(FormatError::BadMagic {
                expected: "RIFF",
                found: [riff[0], riff[1], riff[2], riff[3]],
            });
        }
        let _riff_size = reader.u32()?;
        let wave = reader.bytes(4)?;
        if wave != b"WAVE" {
            return Err(FormatError::BadMagic {
                expected: "WAVE",
                found: [wave[0], wave[1], wave[2], wave[3]],
            });
        }

        let mut format: Option<(u16, u16, u32, u32, u16, u16)> = None;
        let mut pcm: Option<Vec<u8>> = None;
        let mut cue_points: Vec<u32> = Vec::new();

        while reader.remaining() >= 8 {
            let id = reader.bytes(4)?;
            let chunk_id = [id[0], id[1], id[2], id[3]];
            let chunk_len = reader.u32()? as usize;
            let start = reader.position();

            let available = reader.remaining();
            if chunk_len > available {
                return Err(FormatError::Truncated {
                    offset: start,
                    needed: chunk_len,
                    available,
                });
            }

            match &chunk_id {
                b"fmt " => {
                    if chunk_len < 16 {
                        return Err(FormatError::InvalidData("chunk fmt con menos de 16 bytes"));
                    }
                    format = Some((
                        reader.u16()?,
                        reader.u16()?,
                        reader.u32()?,
                        reader.u32()?,
                        reader.u16()?,
                        reader.u16()?,
                    ));
                }
                b"data" => {
                    pcm = Some(reader.bytes(chunk_len)?.to_vec());
                }
                b"cue " if chunk_len >= 4 => {
                    let count = reader.u32()? as usize;
                    let available_points = (chunk_len - 4) / 24;
                    for _ in 0..count.min(available_points) {
                        let _id = reader.u32()?;
                        let _position = reader.u32()?;
                        let _chunk = reader.bytes(4)?;
                        let _chunk_start = reader.u32()?;
                        let _block_start = reader.u32()?;
                        cue_points.push(reader.u32()?);
                    }
                }
                _ => {}
            }

            let mut next = start + chunk_len;
            if chunk_len % 2 == 1 {
                next += 1;
            }
            reader.seek(next.min(data.len()))?;
        }

        let (format_tag, channels, sample_rate, byte_rate, block_align, bits_per_sample) =
            format.ok_or(FormatError::InvalidData("WAV sin chunk fmt"))?;
        let pcm = pcm.ok_or(FormatError::InvalidData("WAV sin chunk data"))?;

        let loop_points = if cue_points.len() >= 2 {
            Some(LoopPoints {
                start: cue_points[0],
                end: cue_points[1],
            })
        } else {
            None
        };

        Ok(Self {
            format_tag,
            channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
            data: pcm,
            loop_points,
        })
    }

    /// Número de frames de muestra del chunk `data`.
    pub fn sample_frames(&self) -> usize {
        if self.block_align == 0 {
            0
        } else {
            self.data.len() / self.block_align as usize
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(id);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn fmt_chunk(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block_align = channels * bits / 8;
        let mut payload = Vec::new();
        payload.extend_from_slice(&tag.to_le_bytes());
        payload.extend_from_slice(&channels.to_le_bytes());
        payload.extend_from_slice(&rate.to_le_bytes());
        payload.extend_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
        payload.extend_from_slice(&block_align.to_le_bytes());
        payload.extend_from_slice(&bits.to_le_bytes());
        chunk(b"fmt ", &payload)
    }

    fn build_wav(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(b"WAVE");
        for c in chunks {
            body.extend_from_slice(c);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn parses_pcm_wav() {
        let pcm = vec![0u8, 1, 2, 3, 4, 5, 6, 7];
        let data = build_wav(&[
            fmt_chunk(WAVE_FORMAT_PCM, 1, 22050, 16),
            chunk(b"data", &pcm),
        ]);
        let wav = Wav::parse(data).expect("WAV válido");

        assert_eq!(wav.format_tag, WAVE_FORMAT_PCM);
        assert_eq!(wav.channels, 1);
        assert_eq!(wav.sample_rate, 22050);
        assert_eq!(wav.bits_per_sample, 16);
        assert_eq!(wav.data, pcm);
        assert_eq!(wav.sample_frames(), 4);
        assert_eq!(wav.loop_points, None);
    }

    #[test]
    fn reads_loop_points_and_skips_unknown_chunks() {
        let pcm = vec![0u8; 16];
        let mut cue = Vec::new();
        cue.extend_from_slice(&2u32.to_le_bytes());
        for (id, sample) in [(1u32, 100u32), (2, 900)] {
            cue.extend_from_slice(&id.to_le_bytes());
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(b"data");
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&sample.to_le_bytes());
        }

        let data = build_wav(&[
            fmt_chunk(WAVE_FORMAT_PCM, 2, 44100, 16),
            chunk(b"LIST", b"INFOxxxx"),
            chunk(b"cue ", &cue),
            chunk(b"data", &pcm),
        ]);
        let wav = Wav::parse(data).expect("WAV válido");
        assert_eq!(
            wav.loop_points,
            Some(LoopPoints {
                start: 100,
                end: 900
            })
        );
        assert_eq!(wav.data.len(), 16);
    }

    #[test]
    fn rejects_bad_magic_missing_data_and_truncation() {
        let mut data = build_wav(&[
            fmt_chunk(WAVE_FORMAT_PCM, 1, 8000, 8),
            chunk(b"data", &[0; 4]),
        ]);
        data[0] = b'X';
        assert!(matches!(
            Wav::parse(data),
            Err(FormatError::BadMagic { .. })
        ));

        let data = build_wav(&[fmt_chunk(WAVE_FORMAT_PCM, 1, 8000, 8)]);
        assert!(Wav::parse(data).is_err());

        let mut data = build_wav(&[
            fmt_chunk(WAVE_FORMAT_PCM, 1, 8000, 8),
            chunk(b"data", &[0; 4]),
        ]);
        let len = data.len();
        data.truncate(len - 2);
        assert!(Wav::parse(data).is_err());
    }
}
