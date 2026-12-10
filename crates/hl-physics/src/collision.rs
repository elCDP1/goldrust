//! Collision world: the world hull plus entities, ported from
//! `PM_PlayerTraceExt`, `PM_TestPlayerPosition`, `PM_PointContents` and
//! `PM_TraceModel`.
//!
//! The engine traces against a list of `physent_t`. Index 0 is always the
//! world model, and the closest hit wins. Bounding-box entities become a small
//! six-plane hull; brush entities use their own BSP hull, with the offset that
//! `PM_HullForBsp` computes. A rotated brush entity is traced in its local
//! space and the plane normal is rotated back.
//!
//! Reference: `engine/common/pm_trace.c`. The order of the filters, the
//! `allsolid`/`startsolid` post-processing and the hull selection are
//! unchanged. Studio-model hitboxes (`PM_HullForStudio`) and `SOLID_CUSTOM`
//! sweeps are **not** ported yet; the former is documented as a limitation.
//!
//! No mechanic is changed: this is a direct port of the trace aggregation.

use hl_formats::bsp::Bsp;
use hl_formats::{FormatError, Result};
use hl_math::{Basis, Vec3, angle_vectors};

use crate::TraceResult;
use crate::TraceWorld;
use crate::bsp::{BspModel, PLAYER_HULL_MAXS, PLAYER_HULL_MINS};
use crate::hull::{
    CONTENTS_CURRENT_0, CONTENTS_CURRENT_DOWN, CONTENTS_EMPTY, CONTENTS_LAVA, CONTENTS_NONE,
    CONTENTS_SKY, CONTENTS_SLIME, CONTENTS_SOLID, CONTENTS_TRANSLUCENT, CONTENTS_WATER, Hull,
};

/// No interaction with other objects (`SOLID_NOT`).
pub const SOLID_NOT: i32 = 0;
/// Touch on edge, block (`SOLID_BBOX`).
pub const SOLID_BBOX: i32 = 2;
/// Touch on edge, block with BSP clip (`SOLID_BSP`).
pub const SOLID_BSP: i32 = 4;
/// `SOLID_CUSTOM`: engine callback sweep, not ported.
pub const SOLID_CUSTOM: i32 = 5;

/// Skip studio models (`PM_STUDIO_IGNORE`).
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
/// Use boxes for studio models (`PM_STUDIO_BOX`).
pub const PM_STUDIO_BOX: i32 = 0x0000_0002;
/// Ignore entities with a non-normal render mode (`PM_GLASS_IGNORE`).
pub const PM_GLASS_IGNORE: i32 = 0x0000_0004;
/// Only trace against the world (`PM_WORLD_ONLY`).
pub const PM_WORLD_ONLY: i32 = 0x0000_0008;
/// Ignore `SOLID_CUSTOM` entities (`PM_CUSTOM_IGNORE`).
pub const PM_CUSTOM_IGNORE: i32 = 0x0000_0010;

/// One collision entity (`physent_t`).
///
/// Only the fields the trace code reads are kept. Studio models are described
/// by `studiomodel = true` so the flags behave correctly, but their hitboxes
/// are not traced: they fall back to the bounding box, as `PM_STUDIO_BOX`
/// does.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysEntity {
    /// Index into [`CollisionWorld::models`] for a brush model.
    pub model: Option<usize>,
    /// Original BSP submodel number (`*N`), used for touched-entity naming so
    /// that Rust reports the same model name as the oracle. `None` for entities
    /// without a brush model.
    pub bsp_model: Option<usize>,
    /// `true` when the entity has a studio model.
    pub studiomodel: bool,
    pub origin: Vec3,
    pub angles: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub solid: i32,
    /// BSP contents for special brushes (`skin` in `physent_t`).
    pub skin: i32,
    pub rendermode: i32,
    /// Entity number for the game layer (`info` in `physent_t`).
    pub info: i32,
    /// `true` for a player entity.
    pub player: bool,
}

impl Default for PhysEntity {
    fn default() -> Self {
        Self {
            model: None,
            bsp_model: None,
            studiomodel: false,
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
            solid: SOLID_NOT,
            skin: CONTENTS_NONE,
            rendermode: 0,
            info: -1,
            player: false,
        }
    }
}

impl PhysEntity {
    /// The world entity: model 0, BSP collision, at the origin.
    pub fn world() -> Self {
        Self {
            model: Some(0),
            bsp_model: Some(0),
            solid: SOLID_BSP,
            info: 0,
            ..Self::default()
        }
    }

    /// A bounding-box entity.
    pub fn bbox(origin: Vec3, mins: Vec3, maxs: Vec3) -> Self {
        Self {
            origin,
            mins,
            maxs,
            solid: SOLID_BBOX,
            ..Self::default()
        }
    }

    /// A brush entity that uses `model`.
    pub fn brush(model: usize, origin: Vec3, angles: Vec3) -> Self {
        Self {
            model: Some(model),
            origin,
            angles,
            solid: SOLID_BSP,
            ..Self::default()
        }
    }

    /// `true` when the entity is rotated (`VectorIsNull(pe->angles)` is false).
    #[inline]
    pub fn is_rotated(&self) -> bool {
        self.angles != Vec3::ZERO
    }
}

/// `true` for the ladder classes that `PM_Ladder` scans.
fn is_ladder(classname: &str) -> bool {
    matches!(
        classname,
        "func_ladder" | "func_ladder_useonly" | "func_ladder_dismount"
    )
}

/// `SOLID_*` value the game library gives a brush class at spawn time.
///
/// Only classes whose collision is a fixed brush are listed. Triggers, point
/// entities and `func_illusionary` do not block and return `None`.
fn brush_solid(classname: &str) -> Option<i32> {
    if is_ladder(classname) {
        return Some(SOLID_NOT);
    }
    match classname {
        "func_wall" | "func_wall_toggle" | "func_breakable" | "func_door"
        | "func_door_rotating" | "func_button" | "func_rot_button" | "func_train" | "func_plat"
        | "func_platrot" | "func_pushable" | "func_rotating" | "func_conveyor"
        | "func_tracktrain" | "func_tank" | "func_tanklaser" | "func_tankrocket"
        | "func_tankmortar" | "func_healthcharger" | "func_recharge" | "momentary_door"
        | "func_water" => Some(SOLID_BSP),
        _ => None,
    }
}

/// World model plus entity list, with the player hull selection.
#[derive(Clone, Debug)]
pub struct CollisionWorld {
    /// BSP models; index 0 is the world model.
    pub models: Vec<BspModel>,
    /// Collision entities; index 0 is the world.
    pub entities: Vec<PhysEntity>,
    /// `pmove->usehull`: 0 standing, 1 ducking, 2 point, 3 large.
    use_hull: usize,
    player_mins: [Vec3; 4],
    player_maxs: [Vec3; 4],
    /// Entity indices that `PM_Ladder` scans (`pmove->moveents`).
    pub move_entities: Vec<usize>,
}

impl CollisionWorld {
    /// Builds the world model from a BSP, with no entities besides the world.
    pub fn from_bsp(bsp: &Bsp) -> Result<Self> {
        let model = BspModel::from_bsp(bsp)?;
        Ok(Self {
            models: vec![model],
            entities: vec![PhysEntity::world()],
            use_hull: 0,
            player_mins: PLAYER_HULL_MINS,
            player_maxs: PLAYER_HULL_MAXS,
            move_entities: Vec::new(),
        })
    }

    /// Builds the world model and every solid brush entity of a real map.
    ///
    /// The entity list is the BSP entity lump, in file order. Index 0 is
    /// `worldspawn`; each later `model "*N"` block whose class spawns as a
    /// solid brush becomes a [`PhysEntity`] with `info` set to its block
    /// index. Point entities, triggers and the moving-entity state are not
    /// spawned here: that belongs to the game layer.
    ///
    /// Block indices are not edict numbers. The game library removes entities
    /// at spawn time, so the original `physent_t.info` differs; use
    /// [`CollisionWorld::entities`] order for local traces and do not compare
    /// `info` with an oracle capture until the game layer exists.
    pub fn from_map(bsp: &Bsp) -> Result<Self> {
        let mut world = Self::from_bsp(bsp)?;
        let blocks = bsp.parse_entities()?;

        for (index, block) in blocks.iter().enumerate().skip(1) {
            let Some(number) = block.model_index() else {
                continue;
            };
            let Some(solid) = brush_solid(block.classname()) else {
                continue;
            };
            let model = BspModel::from_bsp_model(bsp, number)?;
            let model_index = world.add_model(model);
            let origin = block.origin().unwrap_or(Vec3::ZERO);
            let angles = block.angles().unwrap_or(Vec3::ZERO);

            let mut entity = PhysEntity::brush(model_index, origin, angles);
            entity.info = index as i32;
            entity.bsp_model = Some(number);
            entity.solid = solid;

            if is_ladder(block.classname()) {
                entity.skin = crate::hull::CONTENTS_LADDER;
            } else if block.classname() == "func_water" {
                entity.skin = CONTENTS_WATER;
            }

            let entity_index = world.add_entity(entity);
            if is_ladder(block.classname()) {
                world.move_entities.push(entity_index);
            }
        }

        Ok(world)
    }

    /// An empty world for synthetic tests: no models.
    ///
    /// Slot 0 is a placeholder world entity with no model. The trace code
    /// skips it, because the original never has a model-less `physents[0]`.
    pub fn empty() -> Self {
        Self {
            models: Vec::new(),
            entities: vec![PhysEntity {
                solid: SOLID_BSP,
                ..PhysEntity::default()
            }],
            use_hull: 0,
            player_mins: PLAYER_HULL_MINS,
            player_maxs: PLAYER_HULL_MAXS,
            move_entities: Vec::new(),
        }
    }

    /// Adds a model and returns its index.
    pub fn add_model(&mut self, model: BspModel) -> usize {
        self.models.push(model);
        self.models.len() - 1
    }

    /// Adds an entity and returns its index.
    pub fn add_entity(&mut self, entity: PhysEntity) -> usize {
        self.entities.push(entity);
        self.entities.len() - 1
    }

    /// Current player hull (`usehull`).
    #[inline]
    pub fn use_hull(&self) -> usize {
        self.use_hull
    }

    /// Changes the player hull. The caller is responsible for keeping it in
    /// range, as `PM_HullForBsp` does.
    pub fn set_use_hull(&mut self, hull: usize) {
        self.use_hull = hull.min(3);
    }

    /// `player_mins[usehull]`.
    #[inline]
    pub fn player_mins(&self) -> Vec3 {
        self.player_mins[self.use_hull]
    }

    /// `player_maxs[usehull]`.
    #[inline]
    pub fn player_maxs(&self) -> Vec3 {
        self.player_maxs[self.use_hull]
    }

    /// `PM_TestPlayerPosition`: the index of the first entity that contains
    /// the player hull at `pos`, or `None`.
    pub fn test_player_position(&self, pos: Vec3) -> Option<usize> {
        for (index, entity) in self.entities.iter().enumerate() {
            if index == 0 && entity.model.is_none() {
                continue;
            }
            if entity.model.is_some() && entity.solid == SOLID_NOT && entity.skin != CONTENTS_NONE {
                continue;
            }
            if entity.solid == SOLID_CUSTOM {
                // The custom sweep runs in the engine; skip it here.
                continue;
            }

            let Some(resolved) = self.resolve_entity(entity) else {
                continue;
            };
            let hull = resolved.hull();
            let test = entity_to_local(self, entity, pos - resolved.offset());
            if hull.point_contents(hull.first_clip_node, test) == CONTENTS_SOLID {
                return Some(index);
            }
        }
        None
    }

    /// `PM_TraceModel`: trace against one entity's own hull, with the point
    /// hull (`usehull = 2`), as the ladder code does.
    pub fn trace_model(&self, entity: usize, start: Vec3, end: Vec3) -> TraceResult {
        let Some(entity) = self.entities.get(entity) else {
            return TraceResult::default();
        };
        let Some(model_index) = entity.model else {
            return TraceResult::default();
        };
        let Some(model) = self.models.get(model_index) else {
            return TraceResult::default();
        };
        let Some(hull) = model.hull(0) else {
            return TraceResult::default();
        };

        // `PM_TraceModel` uses hull 2 of the model and `usehull = 2`.
        let offset = model.clip_mins(0) - self.player_mins[2] + entity.origin;
        let (start_l, end_l) = world_to_local(entity, &self.mins_basis(entity), start, end, offset);

        let mut trace = hull.trace(start_l, end_l);
        trace.ent = -1;
        if trace.start_solid {
            trace.fraction = 0.0;
        }
        if !trace.start_solid {
            trace.end_pos = start + (end - start) * trace.fraction;
            if entity.is_rotated() {
                trace.plane_normal = rotate_forward(trace.plane_normal, &self.mins_basis(entity));
            }
        }
        trace
    }

    fn mins_basis(&self, entity: &PhysEntity) -> Basis {
        angle_vectors(entity.angles)
    }

    /// Resolves the hull and offset for one entity (`PM_HullForBsp` or
    /// `PM_HullForBox`).
    fn resolve_entity<'a>(&'a self, entity: &PhysEntity) -> Option<Resolved<'a>> {
        if let Some(model_index) = entity.model {
            let model = self.models.get(model_index)?;
            let hull = model.hull_for_player(self.use_hull)?;
            let number = hull_number_for_player(self.use_hull);
            let offset = model.clip_mins(number) - self.player_mins[self.use_hull] + entity.origin;
            return Some(Resolved::Model { hull, offset });
        }

        // A bounding box becomes a hull whose bounds already include the
        // player hull, so the trace point only needs the entity origin.
        let mins = entity.mins - self.player_maxs[self.use_hull];
        let maxs = entity.maxs - self.player_mins[self.use_hull];
        Some(Resolved::Box {
            hull: Hull::box_hull(mins, maxs),
            offset: entity.origin,
        })
    }
}

/// A hull prepared for one entity: borrowed for a brush model, owned for a
/// box because the box depends on the player hull.
enum Resolved<'a> {
    Model { hull: &'a Hull, offset: Vec3 },
    Box { hull: Hull, offset: Vec3 },
}

impl Resolved<'_> {
    fn hull(&self) -> &Hull {
        match self {
            Self::Model { hull, .. } => hull,
            Self::Box { hull, .. } => hull,
        }
    }

    fn offset(&self) -> Vec3 {
        match self {
            Self::Model { offset, .. } => *offset,
            Self::Box { offset, .. } => *offset,
        }
    }
}

/// `usehull` to BSP hull number, as `PM_HullForBsp` does.
#[inline]
pub fn hull_number_for_player(use_hull: usize) -> usize {
    match use_hull {
        1 => 3,
        2 => 0,
        3 => 2,
        _ => 1,
    }
}

/// Rotates a local vector into world space: columns are
/// `(forward, -right, up)`, matching the engine's `AngleMatrix`.
fn rotate_forward(value: Vec3, basis: &Basis) -> Vec3 {
    basis.forward * value.x + (-basis.right) * value.y + basis.up * value.z
}

/// Rotates a world vector into an entity's local space (the inverse of
/// [`rotate_forward`]).
fn rotate_inverse(value: Vec3, basis: &Basis) -> Vec3 {
    Vec3::new(
        value.dot(basis.forward),
        value.dot(-basis.right),
        value.dot(basis.up),
    )
}

/// Converts a world-space point to an entity's local space.
fn entity_to_local(world: &CollisionWorld, entity: &PhysEntity, relative: Vec3) -> Vec3 {
    if entity.is_rotated() {
        rotate_inverse(relative, &world.mins_basis(entity))
    } else {
        relative
    }
}

/// Converts a world-space segment to an entity's local space.
fn world_to_local(
    entity: &PhysEntity,
    basis: &Basis,
    start: Vec3,
    end: Vec3,
    offset: Vec3,
) -> (Vec3, Vec3) {
    if entity.is_rotated() {
        (
            rotate_inverse(start - offset, basis),
            rotate_inverse(end - offset, basis),
        )
    } else {
        (start - offset, end - offset)
    }
}

/// Contents priority (`RankForContents` in `world.h`).
pub fn rank_for_contents(contents: i32) -> i32 {
    match contents {
        CONTENTS_EMPTY => 0,
        CONTENTS_WATER => 1,
        CONTENTS_TRANSLUCENT => 2,
        -9 => 3,  // CONTENTS_CURRENT_0
        -10 => 4, // CONTENTS_CURRENT_90
        -11 => 5, // CONTENTS_CURRENT_180
        -12 => 6, // CONTENTS_CURRENT_270
        -13 => 7, // CONTENTS_CURRENT_UP
        -14 => 8, // CONTENTS_CURRENT_DOWN
        CONTENTS_SLIME => 9,
        CONTENTS_LAVA => 10,
        CONTENTS_SKY => 11,
        CONTENTS_SOLID => 12,
        _ => 13,
    }
}

/// `PM_PointContentsPmove`: returns `(cont, truecont)`.
///
/// `cont` maps a current to water; `true` keeps the current so `PM_CheckWater`
/// can apply it.
fn point_contents_at(models: &[BspModel], entities: &[PhysEntity], point: Vec3) -> (i32, i32) {
    let mut contents = match models.first().and_then(|model| model.hull(0)) {
        Some(hull) => hull.point_contents(hull.first_clip_node, point),
        None => CONTENTS_EMPTY,
    };

    for entity in entities.iter().skip(1) {
        if entity.solid != SOLID_NOT {
            continue;
        }
        // Only brushes can carry special contents.
        let Some(model_index) = entity.model else {
            continue;
        };
        let Some(model) = models.get(model_index) else {
            continue;
        };
        let Some(hull) = model.hull(0) else {
            continue;
        };

        let test = if entity.is_rotated() {
            rotate_inverse(point - entity.origin, &angle_vectors(entity.angles))
        } else {
            point - entity.origin
        };

        if hull.point_contents(hull.first_clip_node, test) == CONTENTS_EMPTY {
            continue;
        }

        if rank_for_contents(entity.skin) > rank_for_contents(contents) {
            contents = entity.skin;
        }
    }

    let true_contents = contents;
    let contents = if (CONTENTS_CURRENT_DOWN..=CONTENTS_CURRENT_0).contains(&contents) {
        CONTENTS_WATER
    } else {
        contents
    };
    (contents, true_contents)
}

/// Closest-hit trace against every entity (`PM_PlayerTraceExt`).
#[allow(clippy::too_many_arguments)]
fn trace_entities(
    models: &[BspModel],
    entities: &[PhysEntity],
    use_hull: usize,
    player_mins: &[Vec3; 4],
    player_maxs: &[Vec3; 4],
    start: Vec3,
    end: Vec3,
    flags: i32,
    ignore_ent: i32,
) -> TraceResult {
    let mut total = TraceResult {
        fraction: 1.0,
        end_pos: end,
        ent: -1,
        ..TraceResult::default()
    };

    for (index, entity) in entities.iter().enumerate() {
        if index != 0 && flags & PM_WORLD_ONLY != 0 {
            break;
        }

        // A world entity without a model only exists in synthetic worlds.
        if index == 0 && entity.model.is_none() {
            continue;
        }

        if ignore_ent >= 0 && index as i32 == ignore_ent {
            continue;
        }

        if entity.model.is_some() && entity.solid == SOLID_NOT && entity.skin != CONTENTS_NONE {
            continue;
        }

        if flags & PM_GLASS_IGNORE != 0 && entity.rendermode != 0 {
            continue;
        }

        if flags & PM_CUSTOM_IGNORE != 0 && entity.solid == SOLID_CUSTOM {
            continue;
        }

        if entity.solid == SOLID_CUSTOM {
            // The custom sweep runs in the engine; skip it here.
            continue;
        }

        // Studio models are traced as boxes. The hitbox path needs studio
        // pose data, which this crate does not own yet.
        if entity.studiomodel && flags & PM_STUDIO_IGNORE != 0 {
            continue;
        }

        // Build the hull and the offset for this entity.
        let Some(resolved) = resolve_for(models, entity, use_hull, player_mins, player_maxs) else {
            continue;
        };
        let hull = resolved.hull();
        let offset = resolved.offset();

        let rotated = entity.solid == SOLID_BSP && entity.is_rotated();
        let basis = angle_vectors(entity.angles);
        let (start_l, end_l) = world_to_local(entity, &basis, start, end, offset);

        let mut trace = hull.trace(start_l, end_l);

        if trace.all_solid {
            trace.start_solid = true;
        }
        if trace.start_solid {
            trace.fraction = 0.0;
        }
        if !trace.start_solid {
            trace.end_pos = start + (end - start) * trace.fraction;
            if rotated {
                trace.plane_normal = rotate_forward(trace.plane_normal, &basis);
            }
        }

        if trace.fraction < total.fraction {
            total = trace;
            total.ent = index as i32;
        }
    }

    total
}

/// Resolves the hull and offset of one entity inside the free trace function.
fn resolve_for<'a>(
    models: &'a [BspModel],
    entity: &PhysEntity,
    use_hull: usize,
    player_mins: &[Vec3; 4],
    player_maxs: &[Vec3; 4],
) -> Option<Resolved<'a>> {
    if let Some(model_index) = entity.model {
        let model = models.get(model_index)?;
        let hull = model.hull_for_player(use_hull)?;
        let number = hull_number_for_player(use_hull);
        let offset = model.clip_mins(number) - player_mins[use_hull] + entity.origin;
        return Some(Resolved::Model { hull, offset });
    }

    let mins = entity.mins - player_maxs[use_hull];
    let maxs = entity.maxs - player_mins[use_hull];
    Some(Resolved::Box {
        hull: Hull::box_hull(mins, maxs),
        offset: entity.origin,
    })
}

impl TraceWorld for CollisionWorld {
    fn player_trace(&mut self, start: Vec3, end: Vec3, flags: i32, ignore_ent: i32) -> TraceResult {
        trace_entities(
            &self.models,
            &self.entities,
            self.use_hull,
            &self.player_mins,
            &self.player_maxs,
            start,
            end,
            flags,
            ignore_ent,
        )
    }

    fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
        point_contents_at(&self.models, &self.entities, point)
    }
}

/// Builds a collision world from a BSP file's bytes.
pub fn collision_world_from_bytes(data: Vec<u8>) -> Result<CollisionWorld> {
    let bsp = Bsp::parse(data)?;
    CollisionWorld::from_bsp(&bsp)
}

/// Builds a collision world from a BSP and rejects a file with no world model.
pub fn collision_world_from_bsp(bsp: &Bsp) -> Result<CollisionWorld> {
    if bsp.models()?.is_empty() {
        return Err(FormatError::InvalidData("BSP with no models"));
    }
    CollisionWorld::from_bsp(bsp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PM_NORMAL;
    use crate::bsp::MAX_MAP_HULLS;

    fn world_with_box() -> (CollisionWorld, usize) {
        let mut world = CollisionWorld::empty();
        // The world entity has no model here, so it never blocks.
        let entity = PhysEntity::bbox(
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(-16.0, -16.0, -16.0),
            Vec3::new(16.0, 16.0, 16.0),
        );
        let index = world.add_entity(entity);
        (world, index)
    }

    #[test]
    fn empty_world_traces_reach_the_end() {
        let mut world = CollisionWorld::empty();
        let end = Vec3::new(100.0, 0.0, 0.0);
        let trace = world.player_trace(Vec3::ZERO, end, PM_NORMAL, -1);
        assert_eq!(trace.fraction, 1.0);
        assert_eq!(trace.end_pos, end);
        assert_eq!(trace.ent, -1);
    }

    #[test]
    fn box_entity_blocks_the_player_hull() {
        let (mut world, entity) = world_with_box();
        let trace = world.player_trace(Vec3::ZERO, Vec3::new(200.0, 0.0, 0.0), PM_NORMAL, -1);

        assert!(!trace.start_solid);
        assert_eq!(trace.ent, entity as i32);
        // The standing hull is 16 wide, so the player stops 32 units before
        // the box centre, minus the split epsilon.
        let expected = (100.0 - 16.0 - 16.0 - 0.03125) / 200.0;
        assert!(
            (trace.fraction - expected).abs() < 1.0e-4,
            "fraction {} expected {}",
            trace.fraction,
            expected
        );
        assert!((trace.plane_normal - Vec3::new(-1.0, 0.0, 0.0)).length() < 1.0e-4);
    }

    #[test]
    fn ignore_entity_skips_the_box() {
        let (mut world, entity) = world_with_box();
        let trace = world.player_trace(
            Vec3::ZERO,
            Vec3::new(200.0, 0.0, 0.0),
            PM_NORMAL,
            entity as i32,
        );
        assert_eq!(trace.fraction, 1.0);
        assert_eq!(trace.ent, -1);
    }

    #[test]
    fn world_only_flag_skips_entities() {
        let (mut world, _) = world_with_box();
        let trace = world.player_trace(Vec3::ZERO, Vec3::new(200.0, 0.0, 0.0), PM_WORLD_ONLY, -1);
        assert_eq!(trace.fraction, 1.0);
        assert_eq!(trace.ent, -1);
    }

    #[test]
    fn closest_entity_wins() {
        let mut world = CollisionWorld::empty();
        world.add_entity(PhysEntity::bbox(
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(-16.0, -16.0, -16.0),
            Vec3::new(16.0, 16.0, 16.0),
        ));
        let near = world.add_entity(PhysEntity::bbox(
            Vec3::new(60.0, 0.0, 0.0),
            Vec3::new(-8.0, -8.0, -8.0),
            Vec3::new(8.0, 8.0, 8.0),
        ));

        let trace = world.player_trace(Vec3::ZERO, Vec3::new(200.0, 0.0, 0.0), PM_NORMAL, -1);
        assert_eq!(trace.ent, near as i32);
        // 60 - 8 - 16 - epsilon.
        let expected = (60.0 - 8.0 - 16.0 - 0.03125) / 200.0;
        assert!((trace.fraction - expected).abs() < 1.0e-4);
    }

    #[test]
    fn start_inside_an_entity_reports_start_solid() {
        let mut world = CollisionWorld::empty();
        world.add_entity(PhysEntity::bbox(
            Vec3::ZERO,
            Vec3::new(-16.0, -16.0, -16.0),
            Vec3::new(16.0, 16.0, 16.0),
        ));

        let trace = world.player_trace(Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0), PM_NORMAL, -1);
        assert!(trace.start_solid);
        assert_eq!(trace.fraction, 0.0);
        assert_eq!(trace.ent, 1);
        assert!(world.test_player_position(Vec3::ZERO).is_some());
        assert!(
            world
                .test_player_position(Vec3::new(100.0, 0.0, 0.0))
                .is_none()
        );
    }

    #[test]
    fn duck_hull_fits_under_a_low_ceiling_that_blocks_the_standing_hull() {
        let mut world = CollisionWorld::empty();
        // A ceiling 20 units above the floor, so the standing hull (36 up)
        // hits it and the duck hull (18 up) does not.
        world.add_entity(PhysEntity::bbox(
            Vec3::new(0.0, 0.0, 50.0),
            Vec3::new(-64.0, -64.0, -16.0),
            Vec3::new(64.0, 64.0, 16.0),
        ));

        let standing = world.player_trace(Vec3::ZERO, Vec3::ZERO, PM_NORMAL, -1);
        assert!(standing.start_solid, "standing hull must not fit");

        world.set_use_hull(1);
        let ducking = world.player_trace(Vec3::ZERO, Vec3::ZERO, PM_NORMAL, -1);
        assert!(!ducking.start_solid, "duck hull must fit");
    }

    fn slab_model() -> BspModel {
        // A thin slab, 20 wide and 4 deep, used to check rotation.
        let hull = Hull::box_hull(Vec3::new(-10.0, -2.0, -2.0), Vec3::new(10.0, 2.0, 2.0));
        let mut hulls: [Option<Hull>; MAX_MAP_HULLS] = [None, None, None, None];
        hulls[1] = Some(hull);
        BspModel::from_hulls(
            hulls,
            Vec3::new(-10.0, -2.0, -2.0),
            Vec3::new(10.0, 2.0, 2.0),
        )
    }

    #[test]
    fn rotated_brush_model_traces_in_local_space() {
        let mut world = CollisionWorld::empty();
        let model = world.add_model(slab_model());
        let entity = world.add_entity(PhysEntity::brush(
            model,
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(0.0, 90.0, 0.0),
        ));

        // With yaw 90 the slab's long axis points along +Y.
        assert_eq!(
            world.test_player_position(Vec3::new(100.0, 8.0, 0.0)),
            Some(entity)
        );
        assert_eq!(world.test_player_position(Vec3::new(100.0, 0.0, 8.0)), None);

        // The plane normal must be rotated back into world space.
        let trace = world.player_trace(
            Vec3::new(100.0, 20.0, 0.0),
            Vec3::new(100.0, -20.0, 0.0),
            PM_NORMAL,
            -1,
        );
        assert_eq!(trace.ent, entity as i32);
        assert!(
            (trace.plane_normal - Vec3::new(0.0, 1.0, 0.0)).length() < 1.0e-4,
            "normal {:?}",
            trace.plane_normal
        );
    }
}
