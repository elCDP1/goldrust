//! Entity table: identity, lifetime, collision fields and think scheduling.
//!
//! GoldSrc keeps entities in one array with a free list; an entity is an index
//! into that array and the index is never recycled while any reference lives.
//! This table keeps the same idea in safe Rust:
//!
//! - [`EntityId`] is an index, `0` is the world;
//! - [`EntityTable::remove`] frees a slot and its id is reused by the next
//!   spawn, as `ED_Free`/`ED_Alloc` do;
//! - thinking is scheduled by a tick number, not by wall-clock time, and the
//!   table is scanned in id order, so a frame is deterministic.
//!
//! It is not a port of `CBaseEntity`: class behaviour (weapons, AI, triggers)
//! arrives with the matching subsystem. Only the fields this layer can verify
//! are here, and no field is guessed.

use hl_math::Vec3;
use hl_physics::state::{FL_ONGROUND, MOVETYPE_NONE, MOVETYPE_WALK};

/// Index of an entity in the table. `0` is the world.
pub type EntityId = u32;

/// The world entity.
pub const WORLD: EntityId = 0;

/// Collision class, with the `SOLID_*` values of the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Solid {
    /// No interaction with other objects.
    Not = 0,
    /// Touch on edge, block.
    Bbox = 2,
    /// Touch on edge, block with BSP clip.
    Bsp = 4,
    /// Touch without blocking.
    Trigger = 1,
}

impl Solid {
    /// `SOLID_*` value.
    pub fn value(self) -> i32 {
        self as i32
    }

    /// Value used by `Solid::from_value`.
    pub fn from_value(value: i32) -> Self {
        match value {
            2 => Self::Bbox,
            4 => Self::Bsp,
            1 => Self::Trigger,
            _ => Self::Not,
        }
    }
}

/// One entity.
#[derive(Clone, Debug)]
pub struct Entity {
    /// Identity in the table.
    pub id: EntityId,
    /// Entity class, from the map or the game code.
    pub classname: String,
    /// World origin.
    pub origin: Vec3,
    /// World angles (pitch, yaw, roll).
    pub angles: Vec3,
    /// Collision box, relative to the origin.
    pub mins: Vec3,
    /// Collision box, relative to the origin.
    pub maxs: Vec3,
    /// Collision class.
    pub solid: Solid,
    /// `MOVETYPE_*` value.
    pub movetype: i32,
    /// Entity flags (`FL_*`).
    pub flags: i32,
    /// Health; `0` for entities without one.
    pub health: f32,
    /// Frame tick when the entity should think next.
    pub next_think: Option<u64>,
    /// `true` after removal; the slot may be reused.
    pub removed: bool,
}

impl Entity {
    /// An entity with the world defaults.
    pub fn new(id: EntityId, classname: &str) -> Self {
        Self {
            id,
            classname: classname.to_string(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
            solid: Solid::Not,
            movetype: MOVETYPE_NONE,
            flags: 0,
            health: 0.0,
            next_think: None,
            removed: false,
        }
    }

    /// `true` when the entity is on the ground.
    pub fn on_ground(&self) -> bool {
        self.flags & FL_ONGROUND != 0
    }

    /// Center of the collision box at the current origin.
    pub fn center(&self) -> Vec3 {
        self.origin + (self.mins + self.maxs) * 0.5
    }

    /// `true` when `point` is inside the collision box.
    pub fn contains(&self, point: Vec3) -> bool {
        let min = self.origin + self.mins;
        let max = self.origin + self.maxs;
        point.x >= min.x
            && point.y >= min.y
            && point.z >= min.z
            && point.x <= max.x
            && point.y <= max.y
            && point.z <= max.z
    }
}

/// Entity storage with a free list.
#[derive(Clone, Debug, Default)]
pub struct EntityTable {
    slots: Vec<Option<Entity>>,
    free: Vec<EntityId>,
}

impl EntityTable {
    /// Empty table with the world in slot 0.
    pub fn new() -> Self {
        let mut table = Self::default();
        let mut world = Entity::new(WORLD, "worldspawn");
        world.solid = Solid::Bsp;
        world.movetype = MOVETYPE_NONE;
        table.slots.push(Some(world));
        table
    }

    /// Number of live entities, including the world.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// `true` when only the world exists.
    pub fn is_empty(&self) -> bool {
        self.len() <= 1
    }

    /// Spawns a new entity and returns its id.
    pub fn spawn(&mut self, classname: &str) -> EntityId {
        let entity = Entity::new(0, classname);
        if let Some(id) = self.free.pop() {
            let mut entity = entity;
            entity.id = id;
            self.slots[id as usize] = Some(entity);
            return id;
        }
        let id = self.slots.len() as EntityId;
        let mut entity = entity;
        entity.id = id;
        self.slots.push(Some(entity));
        id
    }

    /// Spawns an entity and fills it from `build`.
    pub fn spawn_with(&mut self, classname: &str, build: impl FnOnce(&mut Entity)) -> EntityId {
        let id = self.spawn(classname);
        if let Some(entity) = self.get_mut(id) {
            build(entity);
        }
        id
    }

    /// Borrows an entity.
    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        self.slots.get(id as usize)?.as_ref()
    }

    /// Borrows a live entity mutably.
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        self.slots.get_mut(id as usize)?.as_mut()
    }

    /// World entity.
    pub fn world(&self) -> &Entity {
        self.get(WORLD).expect("world always exists")
    }

    /// Marks an entity removed and frees its slot. The world cannot be removed.
    pub fn remove(&mut self, id: EntityId) -> Option<Entity> {
        if id == WORLD {
            return None;
        }
        let slot = self.slots.get_mut(id as usize)?;
        let mut entity = slot.take()?;
        entity.removed = true;
        self.free.push(id);
        Some(entity)
    }

    /// Fills a slot from a map block, keeping the id equal to the block index.
    ///
    /// Used to load a map: block `n` becomes entity `n`, so a collision entity
    /// that records block `n` in `info` maps to the same game entity. This
    /// matches the block index, **not** the original edict number.
    pub fn insert_at(&mut self, id: EntityId, classname: &str) -> &mut Entity {
        while self.slots.len() <= id as usize {
            self.slots.push(None);
        }
        let entity = Entity::new(id, classname);
        self.slots[id as usize] = Some(entity);
        self.slots[id as usize].as_mut().expect("just inserted")
    }

    /// Live entities in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Entity> {
        self.slots.iter().filter_map(Option::as_ref)
    }

    /// Live entities in id order, mutable.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Entity> {
        self.slots.iter_mut().filter_map(Option::as_mut)
    }

    /// Ids whose `next_think` is at or before `tick`, in id order.
    pub fn due(&self, tick: u64) -> Vec<EntityId> {
        self.iter()
            .filter(|entity| entity.next_think.is_some_and(|when| when <= tick))
            .map(|entity| entity.id)
            .collect()
    }

    /// Number of live entities of one class.
    pub fn count(&self, classname: &str) -> usize {
        self.iter()
            .filter(|entity| entity.classname == classname)
            .count()
    }
}

/// Default collision box of a player (`VEC_HULL`).
pub const PLAYER_HULL_MINS: Vec3 = Vec3::new(-16.0, -16.0, -36.0);
/// Default collision box of a player (`VEC_HULL`).
pub const PLAYER_HULL_MAXS: Vec3 = Vec3::new(16.0, 16.0, 36.0);

/// Sets the fields a walking player entity needs.
pub fn make_player(entity: &mut Entity, origin: Vec3, yaw: f32) {
    entity.origin = origin;
    entity.angles = Vec3::new(0.0, yaw, 0.0);
    entity.mins = Vec3::new(-16.0, -16.0, 0.0);
    entity.maxs = Vec3::new(16.0, 16.0, 72.0);
    entity.solid = Solid::Bbox;
    entity.movetype = MOVETYPE_WALK;
    entity.health = 100.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_and_removes_with_a_free_list() {
        let mut table = EntityTable::new();
        assert_eq!(table.len(), 1);

        let a = table.spawn("func_door");
        let b = table.spawn("func_wall");
        assert_eq!((a, b), (1, 2));
        assert_eq!(table.len(), 3);

        table.remove(a).expect("removed");
        assert!(table.get(a).is_none());
        assert_eq!(table.len(), 2);

        let reused = table.spawn("func_button");
        assert_eq!(reused, a, "the slot is reused, as ED_Alloc does");
        assert_eq!(table.get(reused).unwrap().classname, "func_button");
    }

    #[test]
    fn world_cannot_be_removed() {
        let mut table = EntityTable::new();
        assert!(table.remove(WORLD).is_none());
        assert!(table.get(WORLD).is_some());
    }

    #[test]
    fn think_schedule_is_tick_based_and_ordered() {
        let mut table = EntityTable::new();
        let a = table.spawn("a");
        let b = table.spawn("b");
        table.get_mut(a).unwrap().next_think = Some(5);
        table.get_mut(b).unwrap().next_think = Some(5);
        table.get_mut(b).unwrap().next_think = Some(4);

        assert_eq!(table.due(3), Vec::<EntityId>::new());
        assert_eq!(table.due(4), vec![b]);
        assert_eq!(table.due(5), vec![a, b]);
    }

    #[test]
    fn insert_at_keeps_the_block_index() {
        let mut table = EntityTable::new();
        table.insert_at(7, "func_door");
        assert_eq!(table.get(7).unwrap().classname, "func_door");
        assert_eq!(table.len(), 2);
        assert_eq!(table.count("func_door"), 1);
    }

    #[test]
    fn player_box_contains_its_origin() {
        let mut table = EntityTable::new();
        let id = table.spawn("player");
        make_player(
            table.get_mut(id).unwrap(),
            Vec3::new(10.0, 20.0, 30.0),
            90.0,
        );
        let player = table.get(id).unwrap();
        assert!(player.contains(Vec3::new(10.0, 20.0, 31.0)));
        assert!(!player.contains(Vec3::new(10.0, 20.0, 103.0)));
        assert_eq!(player.health, 100.0);
    }
}
