//! Parser de BSP v30 de GoldSrc (Half-Life 1).
//!
//! El formato es el BSP de Quake con los mismos 15 lumps y la versión 30
//! (`HLBSP_VERSION`). Las estructuras y su tamaño están tomadas de
//! `common/bspfile.h` de Xash3D FWGS.
//!
//! Se leen cabecera, directorio de lumps y las tablas tipadas. Los lumps
//! grandes (visibilidad y lightmaps) se devuelven como `&[u8]` sin copiar.
//!
//! Se acepta cualquier BSP v30 válido del juego; un fichero truncado o con un
//! desplazamiento fuera de rango devuelve `FormatError`, nunca pánico.

use std::borrow::Cow;

use hl_math::Vec3;

use crate::error::{FormatError, Result};
use crate::reader::Reader;

/// Versión de BSP de Half-Life 1.
pub const BSP_VERSION_HL: i32 = 30;

/// Número de lumps de la cabecera.
pub const NUM_LUMPS: usize = 15;

/// Identificador de cada lump, en el orden del formato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum LumpId {
    Entities = 0,
    Planes = 1,
    Textures = 2,
    Vertices = 3,
    Visibility = 4,
    Nodes = 5,
    TexInfo = 6,
    Faces = 7,
    Lighting = 8,
    ClipNodes = 9,
    Leafs = 10,
    MarkSurfaces = 11,
    Edges = 12,
    SurfEdges = 13,
    Models = 14,
}

impl LumpId {
    /// Todos los lumps, en orden.
    pub const ALL: [Self; NUM_LUMPS] = [
        Self::Entities,
        Self::Planes,
        Self::Textures,
        Self::Vertices,
        Self::Visibility,
        Self::Nodes,
        Self::TexInfo,
        Self::Faces,
        Self::Lighting,
        Self::ClipNodes,
        Self::Leafs,
        Self::MarkSurfaces,
        Self::Edges,
        Self::SurfEdges,
        Self::Models,
    ];

    /// Índice del lump en la cabecera.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Entrada del directorio de lumps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lump {
    /// Desplazamiento desde el principio del fichero.
    pub file_ofs: usize,
    /// Longitud en bytes.
    pub file_len: usize,
}

/// Plano (`dplane_t`, 20 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    /// Eje dominante: 0..=2 ejes, 3 plano arbitrario.
    pub kind: i32,
}

/// Vértice (`dvertex_t`, 12 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex(pub Vec3);

/// Nodo del BSP (`dnode_t`, 24 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub plane: i32,
    /// Hijos: los negativos son `-(leaf + 1)`.
    pub children: [i16; 2],
    pub mins: [i16; 3],
    pub maxs: [i16; 3],
    pub first_face: u16,
    pub num_faces: u16,
}

/// Hoja del BSP (`dleaf_t`, 28 bytes). La hoja 0 es el sólido genérico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaf {
    pub contents: i32,
    /// Desplazamiento a los datos de visibilidad, `-1` si no hay.
    pub vis_ofs: i32,
    pub mins: [i16; 3],
    pub maxs: [i16; 3],
    pub first_mark_surface: u16,
    pub num_mark_surfaces: u16,
    /// Niveles de sonido ambiente (`AMBIENT_WATER`, `AMBIENT_SKY`, ...).
    pub ambient_level: [u8; 4],
}

/// Nodo de colisión (`dclipnode_t`, 8 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipNode {
    pub plane: i32,
    /// Hijos: los negativos son contenidos (`CONTENTS_*`).
    pub children: [i16; 2],
}

/// Información de textura de una cara (`dtexinfo_t`, 40 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexInfo {
    /// Matriz de textura `[s/t][xyz offset]`.
    pub vecs: [[f32; 4]; 2],
    /// Índice en el lump de texturas, o `-1`.
    pub miptex: i32,
    pub flags: i16,
    /// Extensión de Xash3D; `-1` si no se usa.
    pub face_info: i16,
}

/// Cara del BSP (`dface_t`, 20 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub plane: u16,
    /// `0` o `1`; el original invierte el plano cuando es 1.
    pub side: i16,
    pub first_edge: i32,
    pub num_edges: i16,
    pub texinfo: i16,
    /// Estilos de lightmap (0 = normal, 255 = ninguno).
    pub styles: [u8; 4],
    /// Desplazamiento a los samples de luz, `-1` si no hay.
    pub light_ofs: i32,
}

/// Arista (`dedge_t`, 4 bytes). La arista 0 no se usa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub v: [u16; 2],
}

/// Submodelo del BSP (`dmodel_t`, 64 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub origin: Vec3,
    pub head_node: [i32; 4],
    pub vis_leafs: i32,
    pub first_face: i32,
    pub num_faces: i32,
}

/// Cabecera de una textura del lump `LUMP_TEXTURES` (`mip_t`).
///
/// Si `width` o `height` son cero, la textura no está embebida en el BSP y hay
/// que buscarla en un WAD por el nombre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BspTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Desplazamientos a los cuatro niveles de mip, relativos al inicio de la
    /// estructura de la textura.
    pub offsets: [u32; 4],
    /// Desplazamiento de la estructura `mip_t` dentro del lump de texturas.
    pub lump_offset: usize,
}

impl BspTexture {
    /// `true` si los píxeles viven dentro del BSP.
    #[inline]
    pub fn is_embedded(&self) -> bool {
        self.width != 0 && self.height != 0
    }
}

/// BSP v30 cargado en memoria.
#[derive(Clone, Debug)]
pub struct Bsp {
    data: Vec<u8>,
    version: i32,
    lumps: [Lump; NUM_LUMPS],
}

impl Bsp {
    /// Parsea la cabecera y valida todos los lumps.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&data);
        let version = reader.i32()?;
        if version != BSP_VERSION_HL {
            return Err(FormatError::BadVersion {
                expected: BSP_VERSION_HL,
                found: version,
            });
        }

        let mut lumps = [Lump {
            file_ofs: 0,
            file_len: 0,
        }; NUM_LUMPS];

        for lump in &mut lumps {
            let ofs = reader.i32()?;
            let len = reader.i32()?;
            if ofs < 0 || len < 0 {
                return Err(FormatError::InvalidData(
                    "lump con desplazamiento o longitud negativos",
                ));
            }
            let ofs = ofs as usize;
            let len = len as usize;
            let end = ofs
                .checked_add(len)
                .ok_or(FormatError::InvalidData("lump desborda el fichero"))?;
            if end > data.len() {
                return Err(FormatError::BadOffset {
                    offset: ofs,
                    size: len,
                    len: data.len(),
                });
            }
            *lump = Lump {
                file_ofs: ofs,
                file_len: len,
            };
        }

        Ok(Self {
            data,
            version,
            lumps,
        })
    }

    /// Versión leída de la cabecera (siempre 30 si el parseo tuvo éxito).
    #[inline]
    pub const fn version(&self) -> i32 {
        self.version
    }

    /// Bytes completos del BSP.
    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Entrada del directorio de un lump.
    #[inline]
    pub fn lump(&self, id: LumpId) -> Lump {
        self.lumps[id.index()]
    }

    /// Bytes de un lump, sin copiar.
    #[inline]
    pub fn lump_data(&self, id: LumpId) -> &[u8] {
        let lump = self.lump(id);
        &self.data[lump.file_ofs..lump.file_ofs + lump.file_len]
    }

    /// Lump de entidades crudo.
    ///
    /// Contiene pares clave/valor (`"classname" "worldspawn"`) terminados en
    /// NUL. Se devuelve en bytes porque los mapas de Half-Life incluyen texto en
    /// Latin-1 (por ejemplo `c1a3d.bsp`), que no es UTF-8 válido.
    #[inline]
    pub fn entities_bytes(&self) -> &[u8] {
        self.lump_data(LumpId::Entities)
    }

    /// Lump de entidades como texto, con los bytes no UTF-8 sustituidos por
    /// `U+FFFD`. Las claves y valores ASCII no se alteran.
    pub fn entities(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self.entities_bytes())
    }

    /// Lightmaps crudos (ya sin cabecera).
    #[inline]
    pub fn lighting(&self) -> &[u8] {
        self.lump_data(LumpId::Lighting)
    }

    /// Datos de visibilidad crudos.
    #[inline]
    pub fn visibility(&self) -> &[u8] {
        self.lump_data(LumpId::Visibility)
    }

    /// Tabla de planos.
    pub fn planes(&self) -> Result<Vec<Plane>> {
        const SIZE: usize = 20;
        let data = self.lump_data(LumpId::Planes);
        check_record_size("planes", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(Plane {
                normal: Vec3::from_array(reader.f32_array::<3>()?),
                dist: reader.f32()?,
                kind: reader.i32()?,
            });
        }
        Ok(out)
    }

    /// Tabla de vértices.
    pub fn vertices(&self) -> Result<Vec<Vertex>> {
        const SIZE: usize = 12;
        let data = self.lump_data(LumpId::Vertices);
        check_record_size("vértices", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(Vertex(Vec3::from_array(reader.f32_array::<3>()?)));
        }
        Ok(out)
    }

    /// Tabla de nodos.
    pub fn nodes(&self) -> Result<Vec<Node>> {
        const SIZE: usize = 24;
        let data = self.lump_data(LumpId::Nodes);
        check_record_size("nodos", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(Node {
                plane: reader.i32()?,
                children: reader.i16_array::<2>()?,
                mins: reader.i16_array::<3>()?,
                maxs: reader.i16_array::<3>()?,
                first_face: reader.u16()?,
                num_faces: reader.u16()?,
            });
        }
        Ok(out)
    }

    /// Tabla de hojas. La hoja 0 es el sólido genérico.
    pub fn leaves(&self) -> Result<Vec<Leaf>> {
        const SIZE: usize = 28;
        let data = self.lump_data(LumpId::Leafs);
        check_record_size("hojas", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            let contents = reader.i32()?;
            let vis_ofs = reader.i32()?;
            out.push(Leaf {
                contents,
                vis_ofs,
                mins: reader.i16_array::<3>()?,
                maxs: reader.i16_array::<3>()?,
                first_mark_surface: reader.u16()?,
                num_mark_surfaces: reader.u16()?,
                ambient_level: [reader.u8()?, reader.u8()?, reader.u8()?, reader.u8()?],
            });
        }
        Ok(out)
    }

    /// Tabla de nodos de colisión.
    pub fn clip_nodes(&self) -> Result<Vec<ClipNode>> {
        const SIZE: usize = 8;
        let data = self.lump_data(LumpId::ClipNodes);
        check_record_size("nodos de colisión", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(ClipNode {
                plane: reader.i32()?,
                children: reader.i16_array::<2>()?,
            });
        }
        Ok(out)
    }

    /// Tabla de información de textura.
    pub fn tex_info(&self) -> Result<Vec<TexInfo>> {
        const SIZE: usize = 40;
        let data = self.lump_data(LumpId::TexInfo);
        check_record_size("texinfo", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(TexInfo {
                vecs: [reader.f32_array::<4>()?, reader.f32_array::<4>()?],
                miptex: reader.i32()?,
                flags: reader.i16()?,
                face_info: reader.i16()?,
            });
        }
        Ok(out)
    }

    /// Tabla de caras.
    pub fn faces(&self) -> Result<Vec<Face>> {
        const SIZE: usize = 20;
        let data = self.lump_data(LumpId::Faces);
        check_record_size("caras", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            let mut styles = [0u8; 4];
            for style in &mut styles {
                *style = reader.u8()?;
            }
            out.push(Face {
                plane: reader.u16()?,
                side: reader.i16()?,
                first_edge: reader.i32()?,
                num_edges: reader.i16()?,
                texinfo: reader.i16()?,
                styles,
                light_ofs: reader.i32()?,
            });
        }
        Ok(out)
    }

    /// Tabla de aristas.
    pub fn edges(&self) -> Result<Vec<Edge>> {
        const SIZE: usize = 4;
        let data = self.lump_data(LumpId::Edges);
        check_record_size("aristas", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(Edge {
                v: reader.u16_array::<2>()?,
            });
        }
        Ok(out)
    }

    /// Tabla de superficies de cada cara (`dsurfedge_t`: `i32`).
    pub fn surf_edges(&self) -> Result<Vec<i32>> {
        const SIZE: usize = 4;
        let data = self.lump_data(LumpId::SurfEdges);
        check_record_size("surfedges", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(reader.i32()?);
        }
        Ok(out)
    }

    /// Tabla de marcas de superficie de las hojas (`dmarkface_t`: `u16`).
    pub fn mark_surfaces(&self) -> Result<Vec<u16>> {
        const SIZE: usize = 2;
        let data = self.lump_data(LumpId::MarkSurfaces);
        check_record_size("marksurfaces", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(reader.u16()?);
        }
        Ok(out)
    }

    /// Tabla de submodelos. El modelo 0 es el mundo.
    pub fn models(&self) -> Result<Vec<Model>> {
        const SIZE: usize = 64;
        let data = self.lump_data(LumpId::Models);
        check_record_size("modelos", data.len(), SIZE)?;

        let mut reader = Reader::new(data);
        let mut out = Vec::with_capacity(data.len() / SIZE);
        while reader.remaining() >= SIZE {
            out.push(Model {
                mins: Vec3::from_array(reader.f32_array::<3>()?),
                maxs: Vec3::from_array(reader.f32_array::<3>()?),
                origin: Vec3::from_array(reader.f32_array::<3>()?),
                head_node: reader.i32_array::<4>()?,
                vis_leafs: reader.i32()?,
                first_face: reader.i32()?,
                num_faces: reader.i32()?,
            });
        }
        Ok(out)
    }

    /// Cabeceras de las texturas (`dmiptexlump_t` + `mip_t`).
    pub fn textures(&self) -> Result<Vec<BspTexture>> {
        let data = self.lump_data(LumpId::Textures);
        if data.is_empty() {
            return Ok(Vec::new());
        }

        let mut reader = Reader::new(data);
        let count = reader.i32()?;
        if count < 0 {
            return Err(FormatError::InvalidData("número de texturas negativo"));
        }
        let count = count as usize;

        let mut textures = Vec::with_capacity(count);
        for _ in 0..count {
            let ofs = reader.i32()?;
            if ofs < 0 {
                return Err(FormatError::InvalidData(
                    "desplazamiento de textura negativo (textura externa sin cabecera)",
                ));
            }
            let ofs = ofs as usize;
            if ofs >= data.len() {
                return Err(FormatError::BadOffset {
                    offset: ofs,
                    size: 40,
                    len: data.len(),
                });
            }

            let mut tex_reader = Reader::new(data);
            tex_reader.seek(ofs)?;
            textures.push(BspTexture {
                name: tex_reader.fixed_name(16)?,
                width: tex_reader.u32()?,
                height: tex_reader.u32()?,
                offsets: [
                    tex_reader.u32()?,
                    tex_reader.u32()?,
                    tex_reader.u32()?,
                    tex_reader.u32()?,
                ],
                lump_offset: ofs,
            });
        }

        Ok(textures)
    }

    /// Píxeles de un nivel de mip de una textura embebida.
    ///
    /// Los desplazamientos de `mip_t` son relativos al inicio de la estructura
    /// de la textura. Devuelve el tamaño de nivel calculado por el formato
    /// (`max(1, ancho >> nivel) * max(1, alto >> nivel)`).
    ///
    /// Devuelve `Ok(None)` si el desplazamiento del nivel es cero: el BSP no
    /// guarda ese nivel y el motor lo regenera (es habitual en mapas de
    /// Half-Life).
    pub fn mip_pixels<'a>(
        &'a self,
        texture: &BspTexture,
        level: usize,
    ) -> Result<Option<&'a [u8]>> {
        const HEADER: usize = 40;
        if !texture.is_embedded() {
            return Err(FormatError::InvalidData(
                "la textura no está embebida en el BSP",
            ));
        }
        if level >= 4 {
            return Err(FormatError::InvalidData("nivel de mip fuera de rango"));
        }

        let ofs = texture.offsets[level] as usize;
        if ofs == 0 {
            return Ok(None);
        }
        if ofs < HEADER {
            return Err(FormatError::InvalidData(
                "desplazamiento de mip dentro de la cabecera",
            ));
        }

        let data = self.lump_data(LumpId::Textures);
        let start = texture.lump_offset;
        let size = level_size(texture.width, texture.height, level);

        let begin = start
            .checked_add(ofs)
            .ok_or(FormatError::InvalidData("desbordamiento de mip"))?;
        let end = begin
            .checked_add(size)
            .ok_or(FormatError::InvalidData("desbordamiento de mip"))?;
        if end > data.len() {
            return Err(FormatError::BadOffset {
                offset: begin,
                size,
                len: data.len(),
            });
        }

        Ok(Some(&data[begin..end]))
    }
}

fn check_record_size(label: &'static str, len: usize, size: usize) -> Result<()> {
    if len % size != 0 {
        return Err(match label {
            "planes" => FormatError::InvalidData("lump de planos con tamaño no múltiplo de 20"),
            "vértices" => {
                FormatError::InvalidData("lump de vértices con tamaño no múltiplo de 12")
            }
            "nodos" => FormatError::InvalidData("lump de nodos con tamaño no múltiplo de 24"),
            "hojas" => FormatError::InvalidData("lump de hojas con tamaño no múltiplo de 28"),
            "nodos de colisión" => {
                FormatError::InvalidData("lump de clipnodes con tamaño no múltiplo de 8")
            }
            "texinfo" => FormatError::InvalidData("lump de texinfo con tamaño no múltiplo de 40"),
            "caras" => FormatError::InvalidData("lump de caras con tamaño no múltiplo de 20"),
            "aristas" => FormatError::InvalidData("lump de aristas con tamaño no múltiplo de 4"),
            "surfedges" => {
                FormatError::InvalidData("lump de surfedges con tamaño no múltiplo de 4")
            }
            "marksurfaces" => {
                FormatError::InvalidData("lump de marksurfaces con tamaño no múltiplo de 2")
            }
            "modelos" => FormatError::InvalidData("lump de modelos con tamaño no múltiplo de 64"),
            _ => FormatError::InvalidData("lump con tamaño no válido"),
        });
    }
    Ok(())
}

/// Tamaño en bytes de un nivel de mip.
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

    /// Constructor de BSP sintéticos para tests.
    struct BspBuilder {
        lumps: Vec<Vec<u8>>,
    }

    impl BspBuilder {
        fn new() -> Self {
            Self {
                lumps: vec![Vec::new(); NUM_LUMPS],
            }
        }

        fn set(mut self, id: LumpId, data: Vec<u8>) -> Self {
            self.lumps[id.index()] = data;
            self
        }

        fn build(self) -> Vec<u8> {
            let header_len = 4 + NUM_LUMPS * 8;
            let mut out = Vec::new();
            out.extend_from_slice(&BSP_VERSION_HL.to_le_bytes());

            let mut offset = header_len;
            let mut dir = Vec::with_capacity(NUM_LUMPS);
            for lump in &self.lumps {
                dir.push((offset as i32, lump.len() as i32));
                offset += lump.len();
            }
            for (ofs, len) in dir {
                out.extend_from_slice(&ofs.to_le_bytes());
                out.extend_from_slice(&len.to_le_bytes());
            }
            for lump in &self.lumps {
                out.extend_from_slice(lump);
            }
            out
        }
    }

    fn plane_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        for v in [0.0f32, 0.0, 1.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&0.0f32.to_le_bytes());
        out.extend_from_slice(&2i32.to_le_bytes());
        out
    }

    fn model_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..9 {
            out.extend_from_slice(&0.0f32.to_le_bytes());
        }
        for head in [-1i32, -1, -1, -1] {
            out.extend_from_slice(&head.to_le_bytes());
        }
        for value in [0i32, 0, 2] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    #[test]
    fn parses_minimal_bsp() {
        let entities = b"{\n\"classname\" \"worldspawn\"\n}\0".to_vec();
        let data = BspBuilder::new()
            .set(LumpId::Entities, entities)
            .set(LumpId::Planes, plane_bytes())
            .set(LumpId::Models, model_bytes())
            .build();

        let bsp = Bsp::parse(data).expect("BSP válido");
        assert_eq!(bsp.version(), BSP_VERSION_HL);
        assert!(bsp.entities().contains("worldspawn"));

        let planes = bsp.planes().expect("planos");
        assert_eq!(planes.len(), 1);
        assert_eq!(planes[0].normal, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(planes[0].kind, 2);

        let models = bsp.models().expect("modelos");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].head_node, [-1, -1, -1, -1]);
        assert_eq!(models[0].num_faces, 2);
    }

    #[test]
    fn rejects_wrong_version_and_truncated_header() {
        let mut data = BspBuilder::new().build();
        data[0] = 29;
        assert!(matches!(
            Bsp::parse(data),
            Err(FormatError::BadVersion { found: 29, .. })
        ));

        assert!(Bsp::parse(vec![30, 0, 0, 0]).is_err());
    }

    #[test]
    fn rejects_lump_outside_file() {
        let mut data = BspBuilder::new().build();
        // Primer lump (entities) con longitud enorme.
        data[8..12].copy_from_slice(&0x7fff_ffffi32.to_le_bytes());
        assert!(Bsp::parse(data).is_err());
    }

    #[test]
    fn rejects_lump_with_bad_record_size() {
        let data = BspBuilder::new().set(LumpId::Planes, vec![0u8; 3]).build();
        let bsp = Bsp::parse(data).expect("cabecera válida");
        assert!(bsp.planes().is_err());
    }

    #[test]
    fn parses_embedded_and_external_textures() {
        // Lump de texturas: count=2, dos offsets, luego dos mip_t.
        let header_len: i32 = 4 + 2 * 4;
        let mut lump = Vec::new();
        lump.extend_from_slice(&2i32.to_le_bytes());
        lump.extend_from_slice(&header_len.to_le_bytes());
        lump.extend_from_slice(&(header_len + 380).to_le_bytes());

        let mut mip = Vec::new();
        mip.extend_from_slice(b"stone\0\0\0\0\0\0\0\0\0\0\0");
        mip.extend_from_slice(&16u32.to_le_bytes());
        mip.extend_from_slice(&16u32.to_le_bytes());
        mip.extend_from_slice(&40u32.to_le_bytes());
        mip.extend_from_slice(&104u32.to_le_bytes());
        mip.extend_from_slice(&144u32.to_le_bytes());
        mip.extend_from_slice(&164u32.to_le_bytes());
        // mip0 = 256 bytes de un patrón conocido.
        assert_eq!(mip.len(), 40);
        mip.extend(std::iter::repeat_n(7u8, 256));
        mip.extend(std::iter::repeat_n(8u8, 64));
        mip.extend(std::iter::repeat_n(9u8, 16));
        mip.extend(std::iter::repeat_n(10u8, 4));
        assert_eq!(mip.len(), 380);
        lump.extend_from_slice(&mip);

        let mut external = Vec::new();
        external.extend_from_slice(b"+0button\0\0\0\0\0\0\0\0");
        external.extend_from_slice(&0u32.to_le_bytes());
        external.extend_from_slice(&0u32.to_le_bytes());
        external.extend_from_slice(&[0u8; 16]);
        assert_eq!(external.len(), 40);
        lump.extend_from_slice(&external);

        let data = BspBuilder::new().set(LumpId::Textures, lump).build();
        let bsp = Bsp::parse(data).expect("BSP válido");
        let textures = bsp.textures().expect("texturas");

        assert_eq!(textures.len(), 2);
        assert_eq!(textures[0].name, "stone");
        assert!(textures[0].is_embedded());
        assert!(!textures[1].is_embedded());
        assert_eq!(textures[1].name, "+0button");

        let mip0 = bsp
            .mip_pixels(&textures[0], 0)
            .expect("mip0 válido")
            .expect("mip0 presente");
        assert_eq!(mip0.len(), 256);
        assert!(mip0.iter().all(|b| *b == 7));

        let mip3 = bsp
            .mip_pixels(&textures[0], 3)
            .expect("mip3 válido")
            .expect("mip3 presente");
        assert_eq!(mip3.len(), 4);
        assert!(bsp.mip_pixels(&textures[1], 0).is_err());
    }
}
