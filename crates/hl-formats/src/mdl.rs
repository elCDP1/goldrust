//! GoldSrc `.mdl` studio model parser (studio version 10).
//!
//! Structures from `engine/studio.h` in the Half-Life SDK and from
//! `engine/common/mod_studio.c` in Xash3D FWGS.
//!
//! Every table index in the file (`boneindex`, `meshindex`, `triindex`,
//! `vertindex`, `textureindex`...) is **relative to the start of the file**.
//! Xash3D adds `mod_base` to each one, and `studiomdl` writes them that way.
//! The parser follows the same rule and bounds-checks every offset.
//!
//! This module reads the header, bones, bone controllers, hit boxes, sequence
//! groups, sequences (events and pivots), textures, skin families, body parts,
//! models, meshes, triangles, vertex and normal data, and attachments.
//! Animation sampling and bone transforms come with the renderer.
//!
//! A skin texture in the file is an 8-bit palette image. `mstudiotexture_t.index`
//! points at the `width * height` pixels, and a 768-byte palette follows them
//! (see "the pixels immediately follow the structures" in
//! `ref/gl/gl_studio.c`). The file has no mip levels: the engine generates
//! them at load time.

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Little-endian signature `"IDST"`.
pub const ID_STUDIO: i32 = i32::from_le_bytes(*b"IDST");
/// Little-endian signature `"IDSQ"` of a demand-loaded sequence group.
pub const ID_SEQUENCE_GROUP: i32 = i32::from_le_bytes(*b"IDSQ");
/// Studio model version in Half-Life 1.0 to 1.1.2.2.
pub const STUDIO_VERSION: i32 = 10;
/// Size of `studioseqhdr_t` on disk.
pub const SEQUENCE_GROUP_HEADER_SIZE: usize = 76;
/// Size of `studiohdr_t` on disk.
pub const STUDIO_HEADER_SIZE: usize = 244;
/// Size of `mstudiobone_t` on disk.
pub const BONE_SIZE: usize = 112;
/// Size of `mstudiobonecontroller_t` on disk.
pub const BONE_CONTROLLER_SIZE: usize = 24;
/// Size of `mstudiobbox_t` on disk.
pub const HITBOX_SIZE: usize = 32;
/// Size of `mstudioseqgroup_t` on disk.
pub const SEQUENCE_GROUP_SIZE: usize = 104;
/// Size of `mstudioseqdesc_t` on disk.
pub const SEQUENCE_SIZE: usize = 176;
/// Size of `mstudioevent_t` on disk.
pub const EVENT_SIZE: usize = 76;
/// Size of `mstudiopivot_t` on disk.
pub const PIVOT_SIZE: usize = 20;
/// Size of `mstudiobodyparts_t` on disk.
pub const BODY_PART_SIZE: usize = 76;
/// Size of `mstudiomodel_t` on disk.
pub const MODEL_SIZE: usize = 112;
/// Size of `mstudiomesh_t` on disk.
pub const MESH_SIZE: usize = 20;
/// Size of `mstudiotexture_t` on disk.
pub const TEXTURE_SIZE: usize = 80;
/// Size of `mstudioattachment_t` on disk.
pub const ATTACHMENT_SIZE: usize = 88;
/// Size of one triangle corner on disk: `vertindex`, `normindex`, `s`, `t`.
pub const TRIANGLE_CORNER_SIZE: usize = 8;
/// Size of the palette that follows every skin texture.
pub const TEXTURE_PALETTE_SIZE: usize = 768;

/// `studiohdr_t`: model metadata and the location of every table.
#[derive(Clone, Debug, PartialEq)]
pub struct StudioHeader {
    pub name: String,
    /// File size as written by `studiomdl`.
    pub length: i32,
    pub eye_position: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub bbmin: [f32; 3],
    pub bbmax: [f32; 3],
    pub flags: i32,
    pub num_bones: i32,
    pub bone_index: i32,
    pub num_bone_controllers: i32,
    pub bone_controller_index: i32,
    pub num_hitboxes: i32,
    pub hitbox_index: i32,
    pub num_sequences: i32,
    pub sequence_index: i32,
    pub num_sequence_groups: i32,
    pub sequence_group_index: i32,
    pub num_textures: i32,
    pub texture_index: i32,
    pub texture_data_index: i32,
    pub num_skin_refs: i32,
    pub num_skin_families: i32,
    pub skin_index: i32,
    pub num_body_parts: i32,
    pub body_part_index: i32,
    pub num_attachments: i32,
    pub attachment_index: i32,
    pub sound_table: i32,
    pub sound_index: i32,
    pub num_sound_groups: i32,
    pub sound_group_index: i32,
    pub num_transitions: i32,
    pub transition_index: i32,
}

/// `mstudiobone_t`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    /// Parent bone index; -1 for the root bone.
    pub parent: i32,
    pub flags: i32,
    /// Controller index per degree of freedom; -1 means none.
    pub controllers: [i32; 6],
    /// Default values of the six degrees of freedom.
    pub value: [f32; 6],
    pub scale: [f32; 6],
}

/// `mstudiobonecontroller_t`.
#[derive(Clone, Debug, PartialEq)]
pub struct BoneController {
    pub bone: i32,
    /// `X`, `Y`, `Z`, `XR`, `YR`, `ZR` or `M`; see `STUDIO_*` motion flags.
    pub controller_type: i32,
    pub start: f32,
    pub end: f32,
    /// Byte value at rest.
    pub rest: i32,
    /// User controller 0-3, or 4 for the mouth.
    pub index: i32,
}

/// `mstudiobbox_t`: one hit box attached to a bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitBox {
    pub bone: i32,
    pub group: i32,
    pub bbmin: [f32; 3],
    pub bbmax: [f32; 3],
}

/// `mstudioseqgroup_t`: a demand-loaded sequence group (`*.01.mdl`).
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceGroup {
    pub label: String,
    pub name: String,
}

/// `mstudioevent_t`: one event inside a sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceEvent {
    pub frame: i32,
    pub event: i32,
    pub event_type: i32,
    pub options: String,
}

/// `mstudiopivot_t`: a foot pivot of a sequence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pivot {
    pub origin: [f32; 3],
    pub start: i32,
    pub end: i32,
}

/// `mstudioseqdesc_t` plus its events and pivots.
#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    pub label: String,
    pub fps: f32,
    /// `STUDIO_LOOPING` and other flags.
    pub flags: i32,
    pub activity: i32,
    pub activity_weight: i32,
    pub num_frames: i32,
    pub motion_type: i32,
    pub motion_bone: i32,
    pub linear_movement: [f32; 3],
    pub bbmin: [f32; 3],
    pub bbmax: [f32; 3],
    pub num_blends: i32,
    /// Offset of the animation data, relative to the sequence group base.
    pub anim_index: i32,
    pub blend_type: [i32; 2],
    pub blend_start: [f32; 2],
    pub blend_end: [f32; 2],
    pub blend_parent: i32,
    /// Sequence group that holds the animation data; 0 is this file.
    pub sequence_group: i32,
    pub entry_node: i32,
    pub exit_node: i32,
    pub node_flags: i32,
    pub next_sequence: i32,
    pub events: Vec<SequenceEvent>,
    pub pivots: Vec<Pivot>,
}

/// `mstudiotexture_t`: skin texture metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub name: String,
    /// `STUDIO_NF_*` flags.
    pub flags: i32,
    pub width: i32,
    pub height: i32,
    /// Offset of the raw texture data, relative to the start of the file.
    pub index: i32,
}

/// `mstudioattachment_t`: a named point on a bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub attachment_type: i32,
    pub bone: i32,
    pub origin: [f32; 3],
    pub vectors: [[f32; 3]; 3],
}

/// One vertex of a triangle command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MeshVertex {
    /// Vertex index into the model vertex array.
    pub vertex: i16,
    /// Normal index into the model or mesh normal array.
    pub normal: i16,
    /// Texture `s` coordinate in 1/16 texel units.
    pub s: i16,
    /// Texture `t` coordinate in 1/16 texel units.
    pub t: i16,
}

/// One command of a mesh triangle stream.
///
/// A mesh stores `num_tris` triangles as a sequence of strips and fans, each
/// introduced by a signed vertex count: positive is a triangle strip, negative
/// is a triangle fan, and zero ends the stream (see `R_StudioDrawNormalMesh`
/// in Xash3D). A strip or fan of `n` vertices holds `n - 2` triangles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriangleCommand {
    Strip(Vec<MeshVertex>),
    Fan(Vec<MeshVertex>),
}

impl TriangleCommand {
    pub fn vertices(&self) -> &[MeshVertex] {
        match self {
            Self::Strip(vertices) | Self::Fan(vertices) => vertices,
        }
    }

    /// Number of triangles this command draws.
    pub fn triangle_count(&self) -> usize {
        self.vertices().len().saturating_sub(2)
    }
}

/// `mstudiomesh_t` plus its triangle commands.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub num_norms: i32,
    /// Offset of the per-mesh normal array; 0 when the model normals are used.
    pub norm_index: i32,
    /// Index into the skin reference table.
    pub skin_ref: i32,
    /// Triangle count declared by the header.
    pub num_triangles: i32,
    pub commands: Vec<TriangleCommand>,
}

/// `mstudiomodel_t`: one sub-model of a body part.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub name: String,
    pub model_type: i32,
    pub bounding_radius: f32,
    pub vertices: Vec<[f32; 3]>,
    /// Bone index per vertex (one byte each).
    pub vertex_bones: Vec<u8>,
    pub normals: Vec<[f32; 3]>,
    /// Bone index per normal (one byte each).
    pub normal_bones: Vec<u8>,
    pub meshes: Vec<Mesh>,
}

/// `mstudiobodyparts_t` plus its models.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyPart {
    pub name: String,
    /// Model index that this body part uses by default.
    pub base: i32,
    pub models: Vec<Model>,
}

/// A separate animation file (`model.01.mdl`, `model.02.mdl`...).
///
/// These files hold no geometry: a 76-byte `studioseqhdr_t` and then the
/// animation data that the main model references through `anim_index`.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceGroupData {
    pub name: String,
    pub length: i32,
    data: Vec<u8>,
}

impl SequenceGroupData {
    /// Parses a sequence group file.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let id = reader.i32()?;
        if id != ID_SEQUENCE_GROUP {
            return Err(FormatError::BadMagic {
                expected: "IDSQ",
                found: id.to_le_bytes(),
            });
        }
        let version = reader.i32()?;
        if version != STUDIO_VERSION {
            return Err(FormatError::BadVersion {
                expected: STUDIO_VERSION,
                found: version,
            });
        }
        let name = reader.fixed_name(64)?;
        let length = reader.i32()?;
        if length < SEQUENCE_GROUP_HEADER_SIZE as i32 || length as usize > data.len() {
            return Err(FormatError::BadOffset {
                offset: 0,
                size: length.max(0) as usize,
                len: data.len(),
            });
        }

        Ok(Self { name, length, data })
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Studio model loaded in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Mdl {
    header: StudioHeader,
    bones: Vec<Bone>,
    bone_controllers: Vec<BoneController>,
    hitboxes: Vec<HitBox>,
    sequences: Vec<Sequence>,
    sequence_groups: Vec<SequenceGroup>,
    textures: Vec<Texture>,
    /// Skin reference table: `num_skin_families` rows of `num_skin_refs`
    /// texture indices.
    skin_refs: Vec<Vec<i16>>,
    body_parts: Vec<BodyPart>,
    attachments: Vec<Attachment>,
    /// The original file, kept for texture pixels and animation data.
    data: Vec<u8>,
}

impl Mdl {
    /// Parses a complete `.mdl` file.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let header = read_header(&mut reader)?;
        let file_len = data.len();

        if header.length < STUDIO_HEADER_SIZE as i32 {
            return Err(FormatError::InvalidData(
                "model length below the header size",
            ));
        }
        if header.length as usize > file_len {
            return Err(FormatError::BadOffset {
                offset: 0,
                size: header.length as usize,
                len: file_len,
            });
        }

        let bones = read_bones(&mut reader, file_len, &header)?;
        let bone_controllers = read_bone_controllers(&mut reader, file_len, &header)?;
        let hitboxes = read_hitboxes(&mut reader, file_len, &header)?;
        let sequence_groups = read_sequence_groups(&mut reader, file_len, &header)?;
        let sequences = read_sequences(&mut reader, file_len, &header)?;
        let textures = read_textures(&mut reader, file_len, &header)?;
        let skin_refs = read_skin_refs(&mut reader, file_len, &header)?;
        let body_parts = read_body_parts(&mut reader, file_len, &header)?;
        let attachments = read_attachments(&mut reader, file_len, &header)?;

        Ok(Self {
            header,
            bones,
            bone_controllers,
            hitboxes,
            sequences,
            sequence_groups,
            textures,
            skin_refs,
            body_parts,
            attachments,
            data,
        })
    }

    pub fn header(&self) -> &StudioHeader {
        &self.header
    }

    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    pub fn bone_controllers(&self) -> &[BoneController] {
        &self.bone_controllers
    }

    pub fn hitboxes(&self) -> &[HitBox] {
        &self.hitboxes
    }

    pub fn sequences(&self) -> &[Sequence] {
        &self.sequences
    }

    pub fn sequence_groups(&self) -> &[SequenceGroup] {
        &self.sequence_groups
    }

    pub fn textures(&self) -> &[Texture] {
        &self.textures
    }

    pub fn skin_refs(&self) -> &[Vec<i16>] {
        &self.skin_refs
    }

    pub fn body_parts(&self) -> &[BodyPart] {
        &self.body_parts
    }

    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// Raw file bytes; animation data is indexed from here.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns the `width * height` palette indices of a skin texture.
    pub fn texture_pixels(&self, texture: &Texture) -> Result<&[u8]> {
        let size = texture_data_size(texture)?;
        let start = texture_data_start(&self.data, texture)?;
        checked_slice(&self.data, start, size, "texture pixels")
    }

    /// Returns the 768-byte RGB palette that follows the skin pixels.
    pub fn texture_palette(&self, texture: &Texture) -> Result<&[u8]> {
        let pixels = texture_data_size(texture)?;
        let start = texture_data_start(&self.data, texture)?
            .checked_add(pixels)
            .ok_or(FormatError::InvalidData("texture palette overflows"))?;
        checked_slice(&self.data, start, TEXTURE_PALETTE_SIZE, "texture palette")
    }
}

/// Byte size of a texture image, rejected when the size is zero or negative.
fn texture_data_size(texture: &Texture) -> Result<usize> {
    if texture.width <= 0 || texture.height <= 0 {
        return Err(FormatError::InvalidData("texture with an invalid size"));
    }
    (texture.width as usize)
        .checked_mul(texture.height as usize)
        .ok_or(FormatError::InvalidData("texture size overflows"))
}

fn texture_data_start(data: &[u8], texture: &Texture) -> Result<usize> {
    if texture.index < 0 {
        return Err(FormatError::InvalidData("negative texture index"));
    }
    let start = texture.index as usize;
    if start > data.len() {
        return Err(FormatError::BadOffset {
            offset: start,
            size: 0,
            len: data.len(),
        });
    }
    Ok(start)
}

fn checked_slice<'a>(
    data: &'a [u8],
    start: usize,
    size: usize,
    what: &'static str,
) -> Result<&'a [u8]> {
    let end = start
        .checked_add(size)
        .ok_or(FormatError::InvalidData(what))?;
    if end > data.len() {
        return Err(FormatError::BadOffset {
            offset: start,
            size,
            len: data.len(),
        });
    }
    Ok(&data[start..end])
}

fn read_header(reader: &mut Reader<'_>) -> Result<StudioHeader> {
    let id = reader.i32()?;
    if id != ID_STUDIO {
        return Err(FormatError::BadMagic {
            expected: "IDST",
            found: id.to_le_bytes(),
        });
    }

    let version = reader.i32()?;
    if version != STUDIO_VERSION {
        return Err(FormatError::BadVersion {
            expected: STUDIO_VERSION,
            found: version,
        });
    }

    Ok(StudioHeader {
        name: reader.fixed_name(64)?,
        length: reader.i32()?,
        eye_position: reader.f32_array::<3>()?,
        min: reader.f32_array::<3>()?,
        max: reader.f32_array::<3>()?,
        bbmin: reader.f32_array::<3>()?,
        bbmax: reader.f32_array::<3>()?,
        flags: reader.i32()?,
        num_bones: reader.i32()?,
        bone_index: reader.i32()?,
        num_bone_controllers: reader.i32()?,
        bone_controller_index: reader.i32()?,
        num_hitboxes: reader.i32()?,
        hitbox_index: reader.i32()?,
        num_sequences: reader.i32()?,
        sequence_index: reader.i32()?,
        num_sequence_groups: reader.i32()?,
        sequence_group_index: reader.i32()?,
        num_textures: reader.i32()?,
        texture_index: reader.i32()?,
        texture_data_index: reader.i32()?,
        num_skin_refs: reader.i32()?,
        num_skin_families: reader.i32()?,
        skin_index: reader.i32()?,
        num_body_parts: reader.i32()?,
        body_part_index: reader.i32()?,
        num_attachments: reader.i32()?,
        attachment_index: reader.i32()?,
        sound_table: reader.i32()?,
        sound_index: reader.i32()?,
        num_sound_groups: reader.i32()?,
        sound_group_index: reader.i32()?,
        num_transitions: reader.i32()?,
        transition_index: reader.i32()?,
    })
}

/// Moves the reader to a table and returns its entry count.
///
/// Every table is bounds-checked before any allocation, so a corrupt count
/// cannot reserve a large buffer.
fn seek_table(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
    entry_size: usize,
    what: &'static str,
) -> Result<usize> {
    if count < 0 {
        return Err(FormatError::InvalidData(what));
    }
    let count = count as usize;
    if count == 0 {
        return Ok(0);
    }
    if index < 0 {
        return Err(FormatError::InvalidData(what));
    }

    let start = index as usize;
    let size = count
        .checked_mul(entry_size)
        .ok_or(FormatError::InvalidData(what))?;
    let end = start
        .checked_add(size)
        .ok_or(FormatError::InvalidData(what))?;
    if end > file_len {
        return Err(FormatError::BadOffset {
            offset: start,
            size,
            len: file_len,
        });
    }
    reader.seek(start)?;
    Ok(count)
}

fn read_bones(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<Bone>> {
    let count = seek_table(
        reader,
        file_len,
        header.bone_index,
        header.num_bones,
        BONE_SIZE,
        "invalid bone table",
    )?;

    let mut bones = Vec::with_capacity(count);
    for _ in 0..count {
        bones.push(Bone {
            name: reader.fixed_name(32)?,
            parent: reader.i32()?,
            flags: reader.i32()?,
            controllers: reader.i32_array::<6>()?,
            value: reader.f32_array::<6>()?,
            scale: reader.f32_array::<6>()?,
        });
    }
    Ok(bones)
}

fn read_bone_controllers(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<BoneController>> {
    let count = seek_table(
        reader,
        file_len,
        header.bone_controller_index,
        header.num_bone_controllers,
        BONE_CONTROLLER_SIZE,
        "invalid bone controller table",
    )?;

    let mut controllers = Vec::with_capacity(count);
    for _ in 0..count {
        controllers.push(BoneController {
            bone: reader.i32()?,
            controller_type: reader.i32()?,
            start: reader.f32()?,
            end: reader.f32()?,
            rest: reader.i32()?,
            index: reader.i32()?,
        });
    }
    Ok(controllers)
}

fn read_hitboxes(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<HitBox>> {
    let count = seek_table(
        reader,
        file_len,
        header.hitbox_index,
        header.num_hitboxes,
        HITBOX_SIZE,
        "invalid hit box table",
    )?;

    let mut hitboxes = Vec::with_capacity(count);
    for _ in 0..count {
        hitboxes.push(HitBox {
            bone: reader.i32()?,
            group: reader.i32()?,
            bbmin: reader.f32_array::<3>()?,
            bbmax: reader.f32_array::<3>()?,
        });
    }
    Ok(hitboxes)
}

fn read_sequence_groups(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<SequenceGroup>> {
    let count = seek_table(
        reader,
        file_len,
        header.sequence_group_index,
        header.num_sequence_groups,
        SEQUENCE_GROUP_SIZE,
        "invalid sequence group table",
    )?;

    let mut groups = Vec::with_capacity(count);
    for _ in 0..count {
        groups.push(SequenceGroup {
            label: reader.fixed_name(32)?,
            name: reader.fixed_name(64)?,
            // Two legacy fields (`cache` and `data` pointers) follow.
        });
        reader.skip(8)?;
    }
    Ok(groups)
}

fn read_sequences(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<Sequence>> {
    let count = seek_table(
        reader,
        file_len,
        header.sequence_index,
        header.num_sequences,
        SEQUENCE_SIZE,
        "invalid sequence table",
    )?;
    let table_start = reader.position();

    let mut sequences = Vec::with_capacity(count);
    for index in 0..count {
        reader.seek(table_start + index * SEQUENCE_SIZE)?;

        let label = reader.fixed_name(32)?;
        let fps = reader.f32()?;
        let flags = reader.i32()?;
        let activity = reader.i32()?;
        let activity_weight = reader.i32()?;
        let num_events = reader.i32()?;
        let event_index = reader.i32()?;
        let num_frames = reader.i32()?;
        let num_pivots = reader.i32()?;
        let pivot_index = reader.i32()?;
        let motion_type = reader.i32()?;
        let motion_bone = reader.i32()?;
        let linear_movement = reader.f32_array::<3>()?;
        let _auto_move_position = reader.i32()?;
        let _auto_move_angle = reader.i32()?;
        let bbmin = reader.f32_array::<3>()?;
        let bbmax = reader.f32_array::<3>()?;
        let num_blends = reader.i32()?;
        let anim_index = reader.i32()?;
        let blend_type = reader.i32_array::<2>()?;
        let blend_start = reader.f32_array::<2>()?;
        let blend_end = reader.f32_array::<2>()?;
        let blend_parent = reader.i32()?;
        let sequence_group = reader.i32()?;
        let entry_node = reader.i32()?;
        let exit_node = reader.i32()?;
        let node_flags = reader.i32()?;
        let next_sequence = reader.i32()?;

        let events = read_events(reader, file_len, event_index, num_events)?;
        let pivots = read_pivots(reader, file_len, pivot_index, num_pivots)?;

        sequences.push(Sequence {
            label,
            fps,
            flags,
            activity,
            activity_weight,
            num_frames,
            motion_type,
            motion_bone,
            linear_movement,
            bbmin,
            bbmax,
            num_blends,
            anim_index,
            blend_type,
            blend_start,
            blend_end,
            blend_parent,
            sequence_group,
            entry_node,
            exit_node,
            node_flags,
            next_sequence,
            events,
            pivots,
        });
    }
    Ok(sequences)
}

fn read_events(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<SequenceEvent>> {
    let count = seek_table(
        reader,
        file_len,
        index,
        count,
        EVENT_SIZE,
        "invalid sequence event table",
    )?;

    let mut events = Vec::with_capacity(count);
    for _ in 0..count {
        events.push(SequenceEvent {
            frame: reader.i32()?,
            event: reader.i32()?,
            event_type: reader.i32()?,
            options: reader.fixed_name(64)?,
        });
    }
    Ok(events)
}

fn read_pivots(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<Pivot>> {
    let count = seek_table(
        reader,
        file_len,
        index,
        count,
        PIVOT_SIZE,
        "invalid sequence pivot table",
    )?;

    let mut pivots = Vec::with_capacity(count);
    for _ in 0..count {
        pivots.push(Pivot {
            origin: reader.f32_array::<3>()?,
            start: reader.i32()?,
            end: reader.i32()?,
        });
    }
    Ok(pivots)
}

fn read_textures(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<Texture>> {
    let count = seek_table(
        reader,
        file_len,
        header.texture_index,
        header.num_textures,
        TEXTURE_SIZE,
        "invalid texture table",
    )?;

    let mut textures = Vec::with_capacity(count);
    for _ in 0..count {
        textures.push(Texture {
            name: reader.fixed_name(64)?,
            flags: reader.i32()?,
            width: reader.i32()?,
            height: reader.i32()?,
            index: reader.i32()?,
        });
    }
    Ok(textures)
}

fn read_skin_refs(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<Vec<i16>>> {
    if header.num_skin_refs < 0 || header.num_skin_families < 0 {
        return Err(FormatError::InvalidData("negative skin table size"));
    }
    let skin_refs = header.num_skin_refs as usize;
    let families = header.num_skin_families as usize;
    if skin_refs == 0 || families == 0 {
        return Ok(Vec::new());
    }

    let entries = skin_refs
        .checked_mul(families)
        .ok_or(FormatError::InvalidData("skin table overflows"))?;
    if entries > i32::MAX as usize {
        return Err(FormatError::InvalidData("skin table is too large"));
    }
    seek_table(
        reader,
        file_len,
        header.skin_index,
        entries as i32,
        2,
        "invalid skin table",
    )?;

    let mut table = Vec::with_capacity(families);
    for _ in 0..families {
        let mut row = Vec::with_capacity(skin_refs);
        for _ in 0..skin_refs {
            row.push(reader.i16()?);
        }
        table.push(row);
    }
    Ok(table)
}

fn read_body_parts(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<BodyPart>> {
    let count = seek_table(
        reader,
        file_len,
        header.body_part_index,
        header.num_body_parts,
        BODY_PART_SIZE,
        "invalid body part table",
    )?;
    let table_start = reader.position();

    let mut body_parts = Vec::with_capacity(count);
    for index in 0..count {
        reader.seek(table_start + index * BODY_PART_SIZE)?;
        let name = reader.fixed_name(64)?;
        let num_models = reader.i32()?;
        let base = reader.i32()?;
        let model_index = reader.i32()?;

        let models = read_models(reader, file_len, model_index, num_models)?;
        body_parts.push(BodyPart { name, base, models });
    }
    Ok(body_parts)
}

fn read_models(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<Model>> {
    let count = seek_table(
        reader,
        file_len,
        index,
        count,
        MODEL_SIZE,
        "invalid model table",
    )?;
    let table_start = reader.position();

    let mut models = Vec::with_capacity(count);
    for model_index in 0..count {
        reader.seek(table_start + model_index * MODEL_SIZE)?;
        let name = reader.fixed_name(64)?;
        let model_type = reader.i32()?;
        let bounding_radius = reader.f32()?;
        let num_meshes = reader.i32()?;
        let mesh_index = reader.i32()?;
        let num_vertices = reader.i32()?;
        let vertex_bone_index = reader.i32()?;
        let vertex_index = reader.i32()?;
        let num_normals = reader.i32()?;
        let normal_bone_index = reader.i32()?;
        let normal_index = reader.i32()?;
        let _num_groups = reader.i32()?;
        let _group_index = reader.i32()?;

        let vertices = read_vec3_table(reader, file_len, vertex_index, num_vertices)?;
        let vertex_bones = read_byte_table(reader, file_len, vertex_bone_index, num_vertices)?;
        let normals = read_vec3_table(reader, file_len, normal_index, num_normals)?;
        let normal_bones = read_byte_table(reader, file_len, normal_bone_index, num_normals)?;
        let meshes = read_meshes(reader, file_len, mesh_index, num_meshes)?;

        models.push(Model {
            name,
            model_type,
            bounding_radius,
            vertices,
            vertex_bones,
            normals,
            normal_bones,
            meshes,
        });
    }
    Ok(models)
}

fn read_vec3_table(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<[f32; 3]>> {
    let count = seek_table(reader, file_len, index, count, 12, "invalid vector table")?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(reader.f32_array::<3>()?);
    }
    Ok(values)
}

fn read_byte_table(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<u8>> {
    let count = seek_table(reader, file_len, index, count, 1, "invalid byte table")?;
    Ok(reader.bytes(count)?.to_vec())
}

fn read_meshes(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
    count: i32,
) -> Result<Vec<Mesh>> {
    let count = seek_table(
        reader,
        file_len,
        index,
        count,
        MESH_SIZE,
        "invalid mesh table",
    )?;
    let table_start = reader.position();

    let mut meshes = Vec::with_capacity(count);
    for mesh_index in 0..count {
        reader.seek(table_start + mesh_index * MESH_SIZE)?;
        let num_triangles = reader.i32()?;
        let triangle_index = reader.i32()?;
        let skin_ref = reader.i32()?;
        let num_norms = reader.i32()?;
        let norm_index = reader.i32()?;

        meshes.push(Mesh {
            num_norms,
            norm_index,
            skin_ref,
            num_triangles,
            commands: read_triangle_commands(reader, file_len, triangle_index)?,
        });
    }
    Ok(meshes)
}

fn read_triangle_commands(
    reader: &mut Reader<'_>,
    file_len: usize,
    index: i32,
) -> Result<Vec<TriangleCommand>> {
    if index < 0 {
        return Err(FormatError::InvalidData("negative triangle index"));
    }
    let start = index as usize;
    if start >= file_len {
        return Err(FormatError::BadOffset {
            offset: start,
            size: 0,
            len: file_len,
        });
    }
    reader.seek(start)?;

    let mut commands = Vec::new();
    loop {
        let count = reader.i16()?;
        if count == 0 {
            break;
        }

        let vertices = count.unsigned_abs() as usize;
        // Every vertex takes four `i16` values, so the file bounds the count.
        let size = vertices
            .checked_mul(TRIANGLE_CORNER_SIZE)
            .ok_or(FormatError::InvalidData("triangle command is too large"))?;
        let start = reader.position();
        let end = start
            .checked_add(size)
            .ok_or(FormatError::InvalidData("triangle command is too large"))?;
        if end > file_len {
            return Err(FormatError::BadOffset {
                offset: start,
                size,
                len: file_len,
            });
        }

        let mut corners = Vec::with_capacity(vertices);
        for _ in 0..vertices {
            corners.push(MeshVertex {
                vertex: reader.i16()?,
                normal: reader.i16()?,
                s: reader.i16()?,
                t: reader.i16()?,
            });
        }

        if count < 0 {
            commands.push(TriangleCommand::Fan(corners));
        } else {
            commands.push(TriangleCommand::Strip(corners));
        }
    }
    Ok(commands)
}

fn read_attachments(
    reader: &mut Reader<'_>,
    file_len: usize,
    header: &StudioHeader,
) -> Result<Vec<Attachment>> {
    let count = seek_table(
        reader,
        file_len,
        header.attachment_index,
        header.num_attachments,
        ATTACHMENT_SIZE,
        "invalid attachment table",
    )?;

    let mut attachments = Vec::with_capacity(count);
    for _ in 0..count {
        attachments.push(Attachment {
            name: reader.fixed_name(32)?,
            attachment_type: reader.i32()?,
            bone: reader.i32()?,
            origin: reader.f32_array::<3>()?,
            vectors: [
                reader.f32_array::<3>()?,
                reader.f32_array::<3>()?,
                reader.f32_array::<3>()?,
            ],
        });
    }
    Ok(attachments)
}

#[cfg(test)]
mod tests {
    use super::*;

    // `studiohdr_t` field offsets.
    const LENGTH: usize = 72;
    const NUM_BONES: usize = 140;
    const BONE_INDEX: usize = 144;
    const NUM_BONE_CONTROLLERS: usize = 148;
    const BONE_CONTROLLER_INDEX: usize = 152;
    const NUM_HITBOXES: usize = 156;
    const HITBOX_INDEX: usize = 160;
    const NUM_SEQUENCES: usize = 164;
    const SEQUENCE_INDEX: usize = 168;
    const NUM_SEQUENCE_GROUPS: usize = 172;
    const SEQUENCE_GROUP_INDEX: usize = 176;
    const NUM_TEXTURES: usize = 180;
    const TEXTURE_INDEX: usize = 184;
    const NUM_SKIN_REFS: usize = 192;
    const NUM_SKIN_FAMILIES: usize = 196;
    const SKIN_INDEX: usize = 200;
    const NUM_BODY_PARTS: usize = 204;
    const BODY_PART_INDEX: usize = 208;
    const NUM_ATTACHMENTS: usize = 212;
    const ATTACHMENT_INDEX: usize = 216;

    /// Builds a small but complete model. Every offset is patched with the
    /// final file position, exactly like `studiomdl`.
    struct Builder {
        data: Vec<u8>,
    }

    impl Builder {
        fn new(name: &str) -> Self {
            let mut data = vec![0u8; STUDIO_HEADER_SIZE];
            data[..4].copy_from_slice(b"IDST");
            data[4..8].copy_from_slice(&STUDIO_VERSION.to_le_bytes());
            data[8..8 + name.len()].copy_from_slice(name.as_bytes());
            Self { data }
        }

        fn align(&mut self) {
            while self.data.len() % 4 != 0 {
                self.data.push(0);
            }
        }

        fn push(&mut self, bytes: &[u8]) -> i32 {
            let start = self.data.len() as i32;
            self.data.extend_from_slice(bytes);
            start
        }

        fn patch(&mut self, offset: usize, value: i32) {
            self.data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }

        fn write(&mut self, offset: i32, bytes: &[u8]) {
            let start = offset as usize;
            self.data[start..start + bytes.len()].copy_from_slice(bytes);
        }

        fn add_section(&mut self, table_offset: usize, index_offset: usize, count: usize) {
            self.align();
            let start = self.data.len() as i32;
            self.patch(table_offset, start);
            self.patch(index_offset, count as i32);
        }

        fn finish(mut self) -> Vec<u8> {
            self.align();
            let length = self.data.len() as i32;
            self.patch(LENGTH, length);
            self.data
        }
    }

    fn bone(name: &str, parent: i32) -> Vec<u8> {
        let mut data = Vec::new();
        let mut name_bytes = [0u8; 32];
        name_bytes[..name.len()].copy_from_slice(name.as_bytes());
        data.extend_from_slice(&name_bytes);
        data.extend_from_slice(&parent.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes()); // flags
        for controller in 0..6i32 {
            data.extend_from_slice(&(controller - 1).to_le_bytes());
        }
        for value in 0..6i32 {
            data.extend_from_slice(&(value as f32).to_le_bytes());
        }
        for _ in 0..6 {
            data.extend_from_slice(&1.0f32.to_le_bytes());
        }
        data
    }

    fn texture(name: &str, index: i32) -> Vec<u8> {
        let mut data = Vec::new();
        let mut name_bytes = [0u8; 64];
        name_bytes[..name.len()].copy_from_slice(name.as_bytes());
        data.extend_from_slice(&name_bytes);
        data.extend_from_slice(&0i32.to_le_bytes()); // flags
        data.extend_from_slice(&2i32.to_le_bytes());
        data.extend_from_slice(&2i32.to_le_bytes());
        data.extend_from_slice(&index.to_le_bytes());
        data
    }

    fn texture_data() -> Vec<u8> {
        // 2x2 pixels followed by the 768-byte palette.
        let mut data = vec![1u8, 2, 3, 4];
        for byte in 0..TEXTURE_PALETTE_SIZE {
            data.push((byte % 251) as u8);
        }
        data
    }

    /// Builds the sample model used by the tests.
    fn build_model() -> Vec<u8> {
        let mut builder = Builder::new("test");

        let mut bones = bone("root", -1);
        bones.extend(bone("arm", 0));
        builder.add_section(BONE_INDEX, NUM_BONES, 2);
        builder.push(&bones);

        let mut controller = Vec::new();
        controller.extend_from_slice(&1i32.to_le_bytes());
        controller.extend_from_slice(&1i32.to_le_bytes());
        controller.extend_from_slice(&0.0f32.to_le_bytes());
        controller.extend_from_slice(&360.0f32.to_le_bytes());
        controller.extend_from_slice(&0i32.to_le_bytes());
        controller.extend_from_slice(&0i32.to_le_bytes());
        builder.add_section(BONE_CONTROLLER_INDEX, NUM_BONE_CONTROLLERS, 1);
        builder.push(&controller);

        let mut hitbox = Vec::new();
        hitbox.extend_from_slice(&0i32.to_le_bytes());
        hitbox.extend_from_slice(&1i32.to_le_bytes());
        for value in [-1.0f32, -2.0, -3.0, 1.0, 2.0, 3.0] {
            hitbox.extend_from_slice(&value.to_le_bytes());
        }
        builder.add_section(HITBOX_INDEX, NUM_HITBOXES, 1);
        builder.push(&hitbox);

        let mut group = Vec::new();
        let mut label = [0u8; 32];
        label[..2].copy_from_slice(b"g0");
        group.extend_from_slice(&label);
        let mut group_name = [0u8; 64];
        group_name[..9].copy_from_slice(b"test.mdl\0");
        group.extend_from_slice(&group_name);
        group.extend_from_slice(&0i32.to_le_bytes());
        group.extend_from_slice(&0i32.to_le_bytes());
        builder.add_section(SEQUENCE_GROUP_INDEX, NUM_SEQUENCE_GROUPS, 1);
        builder.push(&group);

        // One sequence with one event and one pivot.
        let mut sequence = vec![0u8; SEQUENCE_SIZE];
        let mut label = [0u8; 32];
        label[..4].copy_from_slice(b"idle");
        sequence[..32].copy_from_slice(&label);
        sequence[32..36].copy_from_slice(&30.0f32.to_le_bytes());
        sequence[36..40].copy_from_slice(&1i32.to_le_bytes()); // STUDIO_LOOPING
        sequence[48..52].copy_from_slice(&1i32.to_le_bytes()); // numevents
        sequence[56..60].copy_from_slice(&30i32.to_le_bytes()); // numframes
        sequence[60..64].copy_from_slice(&1i32.to_le_bytes()); // numpivots
        sequence[120..124].copy_from_slice(&1i32.to_le_bytes()); // numblends
        builder.add_section(SEQUENCE_INDEX, NUM_SEQUENCES, 1);
        let sequence_start = builder.push(&sequence);

        let mut event = Vec::new();
        event.extend_from_slice(&12i32.to_le_bytes());
        event.extend_from_slice(&5001i32.to_le_bytes());
        event.extend_from_slice(&0i32.to_le_bytes());
        let mut options = [0u8; 64];
        options[..5].copy_from_slice(b"foot\0");
        event.extend_from_slice(&options);
        let event_start = builder.push(&event);
        builder.patch(sequence_start as usize + 52, event_start);

        let mut pivot = Vec::new();
        for value in [1.0f32, 2.0, 3.0] {
            pivot.extend_from_slice(&value.to_le_bytes());
        }
        pivot.extend_from_slice(&0i32.to_le_bytes());
        pivot.extend_from_slice(&10i32.to_le_bytes());
        let pivot_start = builder.push(&pivot);
        builder.patch(sequence_start as usize + 64, pivot_start);

        builder.align();
        let texture_data_start = builder.push(&texture_data());
        builder.add_section(TEXTURE_INDEX, NUM_TEXTURES, 1);
        builder.push(&texture("skin", texture_data_start));

        builder.patch(NUM_SKIN_REFS, 1);
        builder.patch(NUM_SKIN_FAMILIES, 1);
        builder.align();
        let skin_start = builder.push(&0i16.to_le_bytes());
        builder.patch(SKIN_INDEX, skin_start);

        // Body part with one model, one mesh and one triangle.
        builder.add_section(BODY_PART_INDEX, NUM_BODY_PARTS, 1);
        let body_part_start = builder.push(&[0u8; BODY_PART_SIZE]);

        // Model: 3 vertices, 3 normals, 1 mesh.
        builder.align();
        let model_start = builder.push(&[0u8; MODEL_SIZE]);
        builder.patch(model_start as usize + 72, 1); // nummesh
        builder.patch(model_start as usize + 80, 3); // numverts
        builder.patch(model_start as usize + 92, 3); // numnorms

        let mut vertices = Vec::new();
        for vertex in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for value in vertex {
                vertices.extend_from_slice(&value.to_le_bytes());
            }
        }
        builder.align();
        let vertex_start = builder.push(&vertices);
        builder.patch(model_start as usize + 88, vertex_start);

        builder.align();
        let vertex_bones = builder.push(&[0u8, 0, 1]);
        builder.patch(model_start as usize + 84, vertex_bones);

        let mut normals = Vec::new();
        for _ in 0..3 {
            for value in [0.0f32, 0.0, 1.0] {
                normals.extend_from_slice(&value.to_le_bytes());
            }
        }
        builder.align();
        let normal_start = builder.push(&normals);
        builder.patch(model_start as usize + 100, normal_start);

        builder.align();
        let normal_bones = builder.push(&[0u8, 0, 1]);
        builder.patch(model_start as usize + 96, normal_bones);

        builder.align();
        let mesh_start = builder.push(&[0u8; MESH_SIZE]);
        builder.patch(model_start as usize + 76, mesh_start);
        builder.patch(mesh_start as usize, 1); // numtris
        builder.patch(mesh_start as usize + 8, 0); // skinref

        // One triangle strip of three vertices, then the zero terminator.
        let mut triangle = Vec::new();
        triangle.extend_from_slice(&3i16.to_le_bytes());
        for corner in 0..3i16 {
            triangle.extend_from_slice(&corner.to_le_bytes());
            triangle.extend_from_slice(&corner.to_le_bytes());
            triangle.extend_from_slice(&(corner * 16).to_le_bytes());
            triangle.extend_from_slice(&(corner * 8).to_le_bytes());
        }
        triangle.extend_from_slice(&0i16.to_le_bytes());
        builder.align();
        let triangle_start = builder.push(&triangle);
        builder.patch(mesh_start as usize + 4, triangle_start);

        builder.write(body_part_start, b"body");
        builder.patch(body_part_start as usize + 64, 1); // nummodels
        builder.patch(body_part_start as usize + 68, 0); // base
        builder.patch(body_part_start as usize + 72, model_start);

        // One attachment on bone 1.
        let mut attachment = Vec::new();
        let mut name = [0u8; 32];
        name[..6].copy_from_slice(b"muzzle");
        attachment.extend_from_slice(&name);
        attachment.extend_from_slice(&0i32.to_le_bytes());
        attachment.extend_from_slice(&1i32.to_le_bytes());
        for value in [
            10.0f32, 20.0, 30.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
        ] {
            attachment.extend_from_slice(&value.to_le_bytes());
        }
        builder.add_section(ATTACHMENT_INDEX, NUM_ATTACHMENTS, 1);
        builder.push(&attachment);

        builder.finish()
    }

    #[test]
    fn parses_the_synthetic_model() {
        let mdl = Mdl::parse(build_model()).expect("valid model");

        assert_eq!(mdl.header().name, "test");
        assert_eq!(mdl.header().length as usize, mdl.data().len());

        assert_eq!(mdl.bones().len(), 2);
        assert_eq!(mdl.bones()[0].name, "root");
        assert_eq!(mdl.bones()[0].parent, -1);
        assert_eq!(mdl.bones()[1].parent, 0);
        assert_eq!(mdl.bones()[1].value[5], 5.0);

        assert_eq!(mdl.bone_controllers().len(), 1);
        assert_eq!(mdl.bone_controllers()[0].controller_type, 1);

        assert_eq!(mdl.hitboxes().len(), 1);
        assert_eq!(mdl.hitboxes()[0].bbmax, [1.0, 2.0, 3.0]);

        assert_eq!(mdl.sequence_groups().len(), 1);
        assert_eq!(mdl.sequence_groups()[0].name, "test.mdl");

        let sequence = &mdl.sequences()[0];
        assert_eq!(sequence.label, "idle");
        assert_eq!(sequence.fps, 30.0);
        assert_eq!(sequence.flags & 1, 1);
        assert_eq!(sequence.num_frames, 30);
        assert_eq!(sequence.events.len(), 1);
        assert_eq!(sequence.events[0].event, 5001);
        assert_eq!(sequence.events[0].options, "foot");
        assert_eq!(sequence.pivots.len(), 1);
        assert_eq!(sequence.pivots[0].end, 10);

        assert_eq!(mdl.skin_refs(), &[vec![0i16]]);
        assert_eq!(mdl.attachments().len(), 1);
        assert_eq!(mdl.attachments()[0].name, "muzzle");
        assert_eq!(mdl.attachments()[0].bone, 1);
        assert_eq!(mdl.attachments()[0].origin, [10.0, 20.0, 30.0]);

        let texture = &mdl.textures()[0];
        assert_eq!(texture.name, "skin");
        assert_eq!(texture.width, 2);
        assert_eq!(mdl.texture_pixels(texture).expect("pixels"), &[1, 2, 3, 4]);
        let palette = mdl.texture_palette(texture).expect("palette");
        assert_eq!(palette.len(), TEXTURE_PALETTE_SIZE);
        assert_eq!(palette[250], 250);
        assert_eq!(palette[251], 0);

        let body_part = &mdl.body_parts()[0];
        assert_eq!(body_part.name, "body");
        assert_eq!(body_part.models.len(), 1);

        let model = &body_part.models[0];
        assert_eq!(model.vertices.len(), 3);
        assert_eq!(model.vertices[1], [1.0, 0.0, 0.0]);
        assert_eq!(model.vertex_bones, vec![0, 0, 1]);
        assert_eq!(model.normals[0], [0.0, 0.0, 1.0]);
        assert_eq!(model.normal_bones, vec![0, 0, 1]);

        let mesh = &model.meshes[0];
        assert_eq!(mesh.num_triangles, 1);
        assert_eq!(mesh.commands.len(), 1);
        let command = &mesh.commands[0];
        assert!(matches!(command, TriangleCommand::Strip(_)));
        assert_eq!(command.triangle_count(), 1);
        let vertices = command.vertices();
        assert_eq!(vertices.len(), 3);
        assert_eq!(vertices[2].vertex, 2);
        assert_eq!(vertices[1].normal, 1);
        assert_eq!(vertices[2].s, 32);
        assert_eq!(vertices[2].t, 16);
    }

    #[test]
    fn rejects_bad_magic_version_and_truncation() {
        let mut data = build_model();
        data[0] = b'X';
        assert!(matches!(
            Mdl::parse(data),
            Err(FormatError::BadMagic { .. })
        ));

        let mut data = build_model();
        data[4..8].copy_from_slice(&20i32.to_le_bytes());
        assert!(matches!(
            Mdl::parse(data),
            Err(FormatError::BadVersion { found: 20, .. })
        ));

        let data = build_model();
        assert!(Mdl::parse(data[..100].to_vec()).is_err());
    }

    #[test]
    fn rejects_offsets_outside_the_file() {
        let mut data = build_model();
        // boneindex = 0x7000_0000
        data[BONE_INDEX..BONE_INDEX + 4].copy_from_slice(&0x7000_0000i32.to_le_bytes());
        assert!(matches!(
            Mdl::parse(data),
            Err(FormatError::BadOffset { .. })
        ));

        let mut data = build_model();
        // Negative texture count.
        data[NUM_TEXTURES..NUM_TEXTURES + 4].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(matches!(Mdl::parse(data), Err(FormatError::InvalidData(_))));
    }
}
