//! Runtime map: the BSP, its entity list and its collision world.
//!
//! Loading is the first step of the engine's world state. It resolves the map
//! through the [`Vfs`], parses the BSP30 file, parses the entity lump and
//! builds the collision world from the world model and its solid brushes.
//! Nothing is spawned here: entity lifecycles belong to the game layer.
//!
//! The map owns its BSP. The collision world keeps its own copy of the hulls
//! it needs, so both can be used after loading.

use core::fmt;
use std::path::PathBuf;

use hl_formats::bsp::Bsp;
use hl_formats::entity::Entity;
use hl_math::Vec3;
use hl_physics::collision::CollisionWorld;

use crate::fs::Vfs;

/// Map loading error.
#[derive(Debug)]
pub enum MapError {
    /// The map is not in the search path.
    Missing(String),
    /// The file could not be read.
    Read {
        /// Name that was requested.
        name: String,
        /// Filesystem message.
        message: String,
    },
    /// The BSP parser rejected the file.
    Bsp {
        /// Name that was requested.
        name: String,
        /// Parser message.
        message: String,
    },
    /// The entity lump or the collision world is invalid.
    World {
        /// Name that was requested.
        name: String,
        /// Parser message.
        message: String,
    },
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "map {name} is not in the search path"),
            Self::Read { name, message } => write!(f, "map {name}: {message}"),
            Self::Bsp { name, message } => write!(f, "map {name}: {message}"),
            Self::World { name, message } => write!(f, "map {name}: {message}"),
        }
    }
}

impl std::error::Error for MapError {}

/// A loaded map.
pub struct Map {
    name: String,
    source: PathBuf,
    bsp: Bsp,
    entities: Vec<Entity>,
    collision: CollisionWorld,
}

impl Map {
    /// Loads a map by name (`c1a0`) through the search path.
    pub fn load(vfs: &Vfs, name: &str) -> Result<Self, MapError> {
        let name = name.trim_end_matches(".bsp").to_string();
        let data = vfs
            .read_map(&name)
            .map_err(|error| MapError::Read {
                name: name.clone(),
                message: error.to_string(),
            })?
            .ok_or_else(|| MapError::Missing(name.clone()))?;
        Self::from_bytes(
            &name,
            data,
            vfs.install().maps_path().join(format!("{name}.bsp")),
        )
    }

    /// Builds a map from the bytes of a BSP file.
    pub fn from_bytes(name: &str, data: Vec<u8>, source: PathBuf) -> Result<Self, MapError> {
        let bsp = Bsp::parse(data).map_err(|error| MapError::Bsp {
            name: name.to_string(),
            message: error.to_string(),
        })?;
        let entities = bsp.parse_entities().map_err(|error| MapError::World {
            name: name.to_string(),
            message: error.to_string(),
        })?;
        let collision = CollisionWorld::from_map(&bsp).map_err(|error| MapError::World {
            name: name.to_string(),
            message: error.to_string(),
        })?;
        Ok(Self {
            name: name.to_string(),
            source,
            bsp,
            entities,
            collision,
        })
    }

    /// Map name without the extension.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// File the map was loaded from (a path inside the installation).
    pub fn source(&self) -> &PathBuf {
        &self.source
    }

    /// The parsed BSP.
    pub fn bsp(&self) -> &Bsp {
        &self.bsp
    }

    /// Entity blocks, in file order.
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    /// Collision world with the world model and the solid brushes.
    pub fn collision(&self) -> &CollisionWorld {
        &self.collision
    }

    /// Mutable collision world, for the movement code.
    pub fn collision_mut(&mut self) -> &mut CollisionWorld {
        &mut self.collision
    }

    /// Solid brush entities in the collision world.
    pub fn brush_entities(&self) -> usize {
        self.collision.entities.len().saturating_sub(1)
    }

    /// Every player start, in file order.
    ///
    /// Retail maps use `info_player_start` for single player and
    /// `info_player_deathmatch` for multiplayer; both are returned.
    pub fn spawns(&self) -> Vec<&Entity> {
        self.entities
            .iter()
            .filter(|entity| {
                matches!(
                    entity.classname(),
                    "info_player_start" | "info_player_deathmatch"
                )
            })
            .collect()
    }

    /// Origin of the first player start that has one.
    pub fn first_spawn(&self) -> Option<Vec3> {
        self.spawns().into_iter().find_map(Entity::origin)
    }

    /// Number of embedded textures declared by the map.
    pub fn textures(&self) -> usize {
        self.bsp.textures().map(|list| list.len()).unwrap_or(0)
    }

    /// Number of `*N` brush submodels in the BSP.
    pub fn brush_models(&self) -> usize {
        self.bsp.models().map(|list| list.len()).unwrap_or(0)
    }
}
