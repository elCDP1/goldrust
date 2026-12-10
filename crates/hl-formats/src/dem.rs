//! GoldSrc demo (`.dem`) headers, directory and record stream.
//!
//! Two on-disk variants exist:
//!
//! | Variant | Stamp | Header | Entry | Written by |
//! |---|---|---|---|---|
//! | Half-Life | `"HLDEMO"` | 544 bytes | 92 bytes | original `hl.exe`, ReHLDS HLTV |
//! | Xash3D | `"IDEM"` | 216 bytes | 88 bytes | Xash3D FWGS |
//!
//! Both share the idea: a fixed header with the map, the game directory and
//! the offset of a directory; the directory lists one or more *tracks* with
//! their file offset and length; each track is a stream of commands.
//!
//! This parser reads the header, the directory and the Xash3D record stream.
//! Half-Life records are not decoded yet: their payload embeds the C
//! `demo_info_t` structure (which contains `ref_params_t`, `usercmd_t` and
//! `movevars_t`), so a record cannot be skipped without that exact layout.
//! The frames of an `HLDEMO` track are reported from the directory instead.
//!
//! Parsing is not playback: this module never spawns a server, never applies a
//! network packet and never replays a user command.
//!
//! References: `engine/client/cl_demo.c` in Xash3D FWGS (IDEM header, record
//! commands, `CL_ReadRawNetworkData`) and `HLTV/common/DemoFile.cpp` in ReHLDS
//! (HLDEMO header and directory). No code is copied.

use crate::{FormatError, Result};

/// Xash3D stamp, little-endian `"IDEM"`.
pub const IDEM_MAGIC: u32 = 0x4d45_4449;

/// `HLDEMO` header size (`DemoFile.h`, `demoheader_t`).
const HLDEMO_HEADER_LEN: usize = 544;
/// `HLDEMO` directory entry size (`demoentry_t`).
const HLDEMO_ENTRY_LEN: usize = 92;
/// Xash3D header size (`cl_demo.c`, `demoheader_t`).
const IDEM_HEADER_LEN: usize = 216;
/// Xash3D directory entry size (`demoentry_t`).
const IDEM_ENTRY_LEN: usize = 88;
/// Upper bound for a directory; ReHLDS uses `MAX_DEMO_ENTRY = 1024`.
const MAX_ENTRIES: i32 = 4096;

/// Which writer produced the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemFormat {
    /// Half-Life / ReHLDS: `"HLDEMO"`, demo protocol 5.
    HlDemo,
    /// Xash3D FWGS: `"IDEM"`, demo protocol 3.
    Xash3d,
}

/// File header.
#[derive(Clone, Debug, PartialEq)]
pub struct DemHeader {
    /// Writer variant.
    pub format: DemFormat,
    /// Demo protocol of the writer.
    pub demo_protocol: i32,
    /// Network protocol of the recorded session.
    pub net_protocol: i32,
    /// Map name, as stored.
    pub map: String,
    /// Game directory (`valve`, `bshift`, ...).
    pub game_dir: String,
    /// Xash3D comment, if the variant has one.
    pub comment: Option<String>,
    /// CRC32 of the map (`HLDEMO` only).
    pub map_crc: Option<u32>,
    /// Xash3D recording frame rate (`IDEM` only).
    pub host_fps: Option<f64>,
    /// Offset of the track directory.
    pub directory_offset: usize,
}

/// One track of the directory.
#[derive(Clone, Debug, PartialEq)]
pub struct DemEntry {
    /// `DEMO_STARTUP` (0) or `DEMO_NORMAL` (1).
    pub entry_type: i32,
    /// Track description (`HLDEMO` comment or IDEM text).
    pub description: String,
    /// Entry flags.
    pub flags: i32,
    /// CD track number (`HLDEMO` only).
    pub cd_track: i32,
    /// Track length in seconds.
    pub track_time: f32,
    /// Frames reported by the writer.
    pub frames: i32,
    /// Offset of the track data.
    pub offset: usize,
    /// Length of the track data.
    pub length: usize,
}

impl DemEntry {
    /// End of the track, exclusive.
    pub fn end(&self) -> usize {
        self.offset.saturating_add(self.length)
    }
}

/// Command byte of an Xash3D track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemCommand {
    /// Startup message (`dem_norewind`).
    NoRewind,
    /// Normal network packet (`dem_read`).
    Read,
    /// Level change (`dem_jumptime`).
    JumpTime,
    /// Game data (`dem_userdata`).
    UserData,
    /// Recorded user command (`dem_usercmd`).
    UserCmd,
    /// End of the track (`dem_stop`).
    Stop,
}

impl DemCommand {
    /// Maps the recorded byte.
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::NoRewind),
            2 => Some(Self::Read),
            3 => Some(Self::JumpTime),
            4 => Some(Self::UserData),
            5 => Some(Self::UserCmd),
            6 => Some(Self::Stop),
            _ => None,
        }
    }

    /// Name used by Xash3D's `demo_cmd` table.
    pub fn name(self) -> &'static str {
        match self {
            Self::NoRewind => "dem_norewind",
            Self::Read => "dem_read",
            Self::JumpTime => "dem_jumptime",
            Self::UserData => "dem_userdata",
            Self::UserCmd => "dem_usercmd",
            Self::Stop => "dem_stop",
        }
    }
}

/// One Xash3D track record, borrowed from the file.
#[derive(Clone, Debug, PartialEq)]
pub struct DemRecord<'a> {
    /// Command type.
    pub command: DemCommand,
    /// Seconds since the track start.
    pub timestamp: f32,
    /// Sequence numbers of a network packet (`incoming`, `acknowledged`).
    pub sequence: Option<(i32, i32)>,
    /// User-command sequence numbers (`outgoing_sequence`, `cmd_number`).
    pub usercmd: Option<(i32, i32)>,
    /// Raw payload: packet bytes, user data or the encoded `usercmd_t`.
    pub payload: &'a [u8],
}

impl DemRecord<'_> {
    /// `true` for the record that ends a track.
    pub fn is_stop(&self) -> bool {
        self.command == DemCommand::Stop
    }
}

/// Parsed demo, borrowing the file bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Demo<'a> {
    header: DemHeader,
    entries: Vec<DemEntry>,
    data: &'a [u8],
}

impl<'a> Demo<'a> {
    /// Header.
    pub fn header(&self) -> &DemHeader {
        &self.header
    }

    /// Tracks, in directory order.
    pub fn entries(&self) -> &[DemEntry] {
        &self.entries
    }

    /// Raw bytes of one track.
    pub fn track(&self, index: usize) -> Option<&'a [u8]> {
        let entry = self.entries.get(index)?;
        self.data.get(entry.offset..entry.end())
    }

    /// Reads the record stream of one track.
    ///
    /// Only Xash3D tracks are decoded; an `HLDEMO` track returns
    /// `InvalidData` with the reason, because its records are not
    /// self-delimiting (see the module documentation).
    pub fn records(&self, index: usize) -> Result<Vec<DemRecord<'a>>> {
        if self.header.format == DemFormat::HlDemo {
            return Err(FormatError::InvalidData(
                "HLDEMO track records embed demo_info_t and are not decoded yet",
            ));
        }
        let track = self
            .track(index)
            .ok_or(FormatError::InvalidData("demo track index out of range"))?;

        let mut records = Vec::new();
        let mut pos = 0usize;
        while pos < track.len() {
            let command = *track
                .get(pos)
                .ok_or(FormatError::InvalidData("demo record is truncated"))?;
            let command = DemCommand::from_byte(command)
                .ok_or(FormatError::InvalidData("unknown demo record type"))?;
            pos += 1;
            let timestamp = read_f32(track, &mut pos)?;

            let mut sequence = None;
            let mut usercmd = None;
            let payload = match command {
                DemCommand::NoRewind | DemCommand::Read => {
                    let incoming = read_i32(track, &mut pos)?;
                    let acknowledged = read_i32(track, &mut pos)?;
                    sequence = Some((incoming, acknowledged));
                    let length = read_i32(track, &mut pos)?;
                    if length < 0 {
                        return Err(FormatError::InvalidData("negative demo packet length"));
                    }
                    take(track, &mut pos, length as usize)?
                }
                DemCommand::UserData => {
                    let length = read_i32(track, &mut pos)?;
                    if length < 0 {
                        return Err(FormatError::InvalidData("negative demo data length"));
                    }
                    take(track, &mut pos, length as usize)?
                }
                DemCommand::UserCmd => {
                    let outgoing = read_i32(track, &mut pos)?;
                    let number = read_i32(track, &mut pos)?;
                    usercmd = Some((outgoing, number));
                    let length = read_u16(track, &mut pos)?;
                    take(track, &mut pos, usize::from(length))?
                }
                DemCommand::JumpTime => &[],
                DemCommand::Stop => &[],
            };

            let stop = command == DemCommand::Stop;
            records.push(DemRecord {
                command,
                timestamp,
                sequence,
                usercmd,
                payload,
            });
            if stop {
                break;
            }
        }
        Ok(records)
    }
}

fn read_f32(data: &[u8], pos: &mut usize) -> Result<f32> {
    let bytes = take(data, pos, 4)?;
    Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i32(data: &[u8], pos: &mut usize) -> Result<i32> {
    let bytes = take(data, pos, 4)?;
    Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u16(data: &[u8], pos: &mut usize) -> Result<u16> {
    let bytes = take(data, pos, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn take<'a>(data: &'a [u8], pos: &mut usize, length: usize) -> Result<&'a [u8]> {
    let end = pos
        .checked_add(length)
        .ok_or(FormatError::InvalidData("demo offset overflow"))?;
    let slice = data.get(*pos..end).ok_or(FormatError::Truncated {
        offset: *pos,
        needed: length,
        available: data.len().saturating_sub(*pos),
    })?;
    *pos = end;
    Ok(slice)
}

/// Fixed-size C string: bytes up to the first NUL.
fn c_string(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn read_string(data: &[u8], offset: usize, length: usize) -> Result<String> {
    let bytes = data
        .get(offset..offset + length)
        .ok_or(FormatError::Truncated {
            offset,
            needed: length,
            available: data.len().saturating_sub(offset),
        })?;
    Ok(c_string(bytes))
}

/// Parses a demo file. Header, directory and bounds are validated.
pub fn parse(data: &[u8]) -> Result<Demo<'_>> {
    if data.starts_with(b"HLDEMO") {
        parse_hldemo(data)
    } else if data.len() >= 4
        && u32::from_le_bytes([data[0], data[1], data[2], data[3]]) == IDEM_MAGIC
    {
        parse_idem(data)
    } else {
        Err(FormatError::BadMagic {
            expected: "HLDEMO or IDEM",
            found: [
                data.first().copied().unwrap_or(0),
                data.get(1).copied().unwrap_or(0),
                data.get(2).copied().unwrap_or(0),
                data.get(3).copied().unwrap_or(0),
            ],
        })
    }
}

fn parse_hldemo(data: &[u8]) -> Result<Demo<'_>> {
    if data.len() < HLDEMO_HEADER_LEN {
        return Err(FormatError::Truncated {
            offset: 0,
            needed: HLDEMO_HEADER_LEN,
            available: data.len(),
        });
    }
    let demo_protocol = i32::from_le_bytes(data[8..12].try_into().expect("header checked"));
    let net_protocol = i32::from_le_bytes(data[12..16].try_into().expect("header checked"));
    let map = read_string(data, 16, 260)?;
    let game_dir = read_string(data, 276, 260)?;
    let map_crc = u32::from_le_bytes(data[536..540].try_into().expect("header checked"));
    let directory_offset =
        i32::from_le_bytes(data[540..544].try_into().expect("header checked")) as i64;

    let header = DemHeader {
        format: DemFormat::HlDemo,
        demo_protocol,
        net_protocol,
        map,
        game_dir,
        comment: None,
        map_crc: Some(map_crc),
        host_fps: None,
        directory_offset: usize::try_from(directory_offset)
            .map_err(|_| FormatError::InvalidData("negative demo directory offset"))?,
    };

    let mut pos = header.directory_offset;
    let count = read_i32(data, &mut pos)?;
    if !(0..=MAX_ENTRIES).contains(&count) {
        return Err(FormatError::InvalidData(
            "demo directory count out of range",
        ));
    }
    let mut entries = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let entry_type = read_i32(data, &mut pos)?;
        let description = read_string(data, pos, 64)?;
        pos += 64;
        let flags = read_i32(data, &mut pos)?;
        let cd_track = read_i32(data, &mut pos)?;
        let track_time = read_f32(data, &mut pos)?;
        let frames = read_i32(data, &mut pos)?;
        let offset = read_i32(data, &mut pos)?;
        let length = read_i32(data, &mut pos)?;
        entries.push(make_entry(
            entry_type,
            description,
            flags,
            cd_track,
            track_time,
            frames,
            offset,
            length,
            data.len(),
        )?);
    }

    debug_assert_eq!(HLDEMO_ENTRY_LEN, 92);
    Ok(Demo {
        header,
        entries,
        data,
    })
}

fn parse_idem(data: &[u8]) -> Result<Demo<'_>> {
    if data.len() < IDEM_HEADER_LEN {
        return Err(FormatError::Truncated {
            offset: 0,
            needed: IDEM_HEADER_LEN,
            available: data.len(),
        });
    }
    let demo_protocol = i32::from_le_bytes(data[4..8].try_into().expect("header checked"));
    let net_protocol = i32::from_le_bytes(data[8..12].try_into().expect("header checked"));
    let host_fps = f64::from_le_bytes(data[12..20].try_into().expect("header checked"));
    let map = read_string(data, 20, 64)?;
    let comment = read_string(data, 84, 64)?;
    let game_dir = read_string(data, 148, 64)?;
    let directory_offset =
        i32::from_le_bytes(data[212..216].try_into().expect("header checked")) as i64;

    let header = DemHeader {
        format: DemFormat::Xash3d,
        demo_protocol,
        net_protocol,
        map,
        game_dir,
        comment: Some(comment),
        map_crc: None,
        host_fps: Some(host_fps),
        directory_offset: usize::try_from(directory_offset)
            .map_err(|_| FormatError::InvalidData("negative demo directory offset"))?,
    };

    let mut pos = header.directory_offset;
    let count = read_i32(data, &mut pos)?;
    if !(0..=MAX_ENTRIES).contains(&count) {
        return Err(FormatError::InvalidData(
            "demo directory count out of range",
        ));
    }
    let mut entries = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let entry_type = read_i32(data, &mut pos)?;
        let track_time = read_f32(data, &mut pos)?;
        let frames = read_i32(data, &mut pos)?;
        let offset = read_i32(data, &mut pos)?;
        let length = read_i32(data, &mut pos)?;
        let flags = read_i32(data, &mut pos)?;
        let description = read_string(data, pos, 64)?;
        pos += 64;
        entries.push(make_entry(
            entry_type,
            description,
            flags,
            0,
            track_time,
            frames,
            offset,
            length,
            data.len(),
        )?);
    }

    debug_assert_eq!(IDEM_ENTRY_LEN, 88);
    Ok(Demo {
        header,
        entries,
        data,
    })
}

#[allow(clippy::too_many_arguments)]
fn make_entry(
    entry_type: i32,
    description: String,
    flags: i32,
    cd_track: i32,
    track_time: f32,
    frames: i32,
    offset: i32,
    length: i32,
    file_len: usize,
) -> Result<DemEntry> {
    let offset = usize::try_from(offset)
        .map_err(|_| FormatError::InvalidData("negative demo track offset"))?;
    let length = usize::try_from(length)
        .map_err(|_| FormatError::InvalidData("negative demo track length"))?;
    let end = offset
        .checked_add(length)
        .ok_or(FormatError::InvalidData("demo track range overflow"))?;
    if end > file_len {
        return Err(FormatError::BadOffset {
            offset,
            size: length,
            len: file_len,
        });
    }
    Ok(DemEntry {
        entry_type,
        description,
        flags,
        cd_track,
        track_time,
        frames,
        offset,
        length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idem_demo() -> Vec<u8> {
        // One track with a stop record and a user command.
        let mut track = Vec::new();
        track.push(5u8); // dem_usercmd
        track.extend_from_slice(&0.5f32.to_le_bytes());
        track.extend_from_slice(&7i32.to_le_bytes()); // outgoing sequence
        track.extend_from_slice(&3i32.to_le_bytes()); // cmd number
        track.extend_from_slice(&2u16.to_le_bytes()); // payload bytes
        track.extend_from_slice(&[0xaa, 0xbb]);
        track.push(6u8); // dem_stop
        track.extend_from_slice(&0.75f32.to_le_bytes());

        let mut data = vec![0u8; IDEM_HEADER_LEN];
        data[0..4].copy_from_slice(&IDEM_MAGIC.to_le_bytes());
        data[4..8].copy_from_slice(&3i32.to_le_bytes());
        data[8..12].copy_from_slice(&48i32.to_le_bytes());
        data[12..20].copy_from_slice(&30.0f64.to_le_bytes());
        data[20..26].copy_from_slice(b"c1a0\0\0");
        data[84..91].copy_from_slice(b"oracle\0");
        data[148..153].copy_from_slice(b"valve");
        let track_offset = data.len();
        data.extend_from_slice(&track);

        let directory_offset = data.len();
        data.extend_from_slice(&1i32.to_le_bytes());
        data.extend_from_slice(&1i32.to_le_bytes()); // DEMO_NORMAL
        data.extend_from_slice(&0.75f32.to_le_bytes());
        data.extend_from_slice(&2i32.to_le_bytes()); // frames
        data.extend_from_slice(&(track_offset as i32).to_le_bytes());
        data.extend_from_slice(&(track.len() as i32).to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes()); // flags
        data.extend_from_slice(&[0u8; 64]);
        data[212..216].copy_from_slice(&(directory_offset as i32).to_le_bytes());
        data
    }

    fn hldemo_demo() -> Vec<u8> {
        let mut data = vec![0u8; HLDEMO_HEADER_LEN];
        data[0..6].copy_from_slice(b"HLDEMO");
        data[8..12].copy_from_slice(&5i32.to_le_bytes());
        data[12..16].copy_from_slice(&48i32.to_le_bytes());
        data[16..23].copy_from_slice(b"c1a0\0\0\0");
        data[276..281].copy_from_slice(b"valve");
        data[536..540].copy_from_slice(&0xdead_beefu32.to_le_bytes());
        data.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // track data
        let directory_offset = data.len();
        data.extend_from_slice(&1i32.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes()); // DEMO_STARTUP
        data.extend_from_slice(&[0u8; 64]);
        data.extend_from_slice(&0i32.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes());
        data.extend_from_slice(&12.5f32.to_le_bytes());
        data.extend_from_slice(&740i32.to_le_bytes());
        data.extend_from_slice(&(HLDEMO_HEADER_LEN as i32).to_le_bytes());
        data.extend_from_slice(&8i32.to_le_bytes());
        data[540..544].copy_from_slice(&(directory_offset as i32).to_le_bytes());
        data
    }

    #[test]
    fn reads_the_xash3d_header_and_directory() {
        let bytes = idem_demo();
        let demo = parse(&bytes).unwrap();
        let header = demo.header();
        assert_eq!(header.format, DemFormat::Xash3d);
        assert_eq!(header.demo_protocol, 3);
        assert_eq!(header.net_protocol, 48);
        assert_eq!(header.map, "c1a0");
        assert_eq!(header.game_dir, "valve");
        assert_eq!(header.comment.as_deref(), Some("oracle"));
        assert_eq!(header.host_fps, Some(30.0));
        assert_eq!(demo.entries().len(), 1);
        let entry = &demo.entries()[0];
        assert_eq!(entry.entry_type, 1);
        assert_eq!(entry.frames, 2);
        assert_eq!(entry.track_time, 0.75);
    }

    #[test]
    fn reads_xash3d_records_with_bounds() {
        let bytes = idem_demo();
        let demo = parse(&bytes).unwrap();
        let records = demo.records(0).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].command, DemCommand::UserCmd);
        assert_eq!(records[0].timestamp, 0.5);
        assert_eq!(records[0].usercmd, Some((7, 3)));
        assert_eq!(records[0].payload, &[0xaa, 0xbb]);
        assert!(records[1].is_stop());
        assert_eq!(records[1].timestamp, 0.75);
    }

    #[test]
    fn reads_the_hldemo_header_and_directory() {
        let bytes = hldemo_demo();
        let demo = parse(&bytes).unwrap();
        let header = demo.header();
        assert_eq!(header.format, DemFormat::HlDemo);
        assert_eq!(header.demo_protocol, 5);
        assert_eq!(header.map, "c1a0");
        assert_eq!(header.game_dir, "valve");
        assert_eq!(header.map_crc, Some(0xdead_beef));
        assert_eq!(demo.entries().len(), 1);
        assert_eq!(demo.entries()[0].frames, 740);
        assert_eq!(demo.track(0), Some(&[1, 2, 3, 4, 5, 6, 7, 8][..]));
        assert!(demo.records(0).is_err(), "HLDEMO records are not decoded");
    }

    #[test]
    fn rejects_bad_files() {
        assert!(parse(b"nope").is_err());
        assert!(parse(&[0u8; 8]).is_err());
        let mut demo = idem_demo();
        demo[212..216].copy_from_slice(&20_000i32.to_le_bytes());
        assert!(parse(&demo).is_err(), "directory outside the file");

        let mut demo = idem_demo();
        let entry = demo.len() - 4 - IDEM_ENTRY_LEN;
        demo[entry + 16..entry + 20].copy_from_slice(&9_000i32.to_le_bytes());
        assert!(parse(&demo).is_err(), "track outside the file");

        let mut demo = idem_demo();
        demo.truncate(IDEM_HEADER_LEN + 10);
        assert!(parse(&demo).is_err());
    }

    #[test]
    fn rejects_a_truncated_record() {
        let mut data = idem_demo();
        // Claim a payload longer than the track.
        let track = IDEM_HEADER_LEN;
        data[track + 13..track + 15].copy_from_slice(&60_000u16.to_le_bytes());
        let demo = parse(&data).unwrap();
        assert!(demo.records(0).is_err());
    }
}
