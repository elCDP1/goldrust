//! Game world: entities from a map, a player, and one deterministic frame.
//!
//! Each tick:
//!
//! 1. fires any scheduled targets (trigger_auto on map start, multi_manager
//!    cascades) at their due time;
//! 2. advances moving brush entities (func_door) and writes their new origin
//!    and angles back into the collision world and the entity table;
//! 3. runs the player through `hl_physics::player_move`;
//! 4. copies the resulting state into the player entity;
//! 5. reports the entities that were touched.

use core::fmt;

use hl_engine::Map;
use hl_formats::entity::Entity as MapEntity;
use hl_math::Vec3;
use hl_physics::Usercmd;
use hl_physics::collision::CollisionWorld;
use hl_physics::player_move;
use hl_physics::state::MOVETYPE_PUSH;

use crate::entity::{EntityId, EntityTable, Solid, WORLD};
use crate::player::Player;

/// Game start-up error.
#[derive(Debug)]
pub enum GameError {
    /// The map has no player start.
    NoSpawn,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSpawn => write!(f, "the map has no info_player_start"),
        }
    }
}

impl std::error::Error for GameError {}

/// Result of one tick.
#[derive(Clone, Debug, PartialEq)]
pub struct TickReport {
    /// Tick number, from 0.
    pub tick: u64,
    /// Player origin after the move.
    pub origin: Vec3,
    /// Player velocity after the move.
    pub velocity: Vec3,
    /// `pmove->onground`, `-1` in the air.
    pub on_ground: i32,
    /// Entities touched this tick, including the world (`0`).
    pub touched: Vec<EntityId>,
}

/// A running game world.
pub struct Game {
    tick: u64,
    time: f64,
    map_name: String,
    entities: EntityTable,
    player: Player,
    collision: CollisionWorld,
    entity_blocks: Vec<MapEntity>,
    doors: Vec<DoorState>,
    pending: Vec<(f64, String)>,
}

impl Game {
    /// Builds the world from a loaded map.
    pub fn new(map: &Map) -> Result<Self, GameError> {
        let blocks = map.entities();
        let mut entities = EntityTable::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 || index == WORLD as usize {
                continue;
            }
            let classname = block.classname().to_string();
            let origin = block.origin().unwrap_or(Vec3::ZERO);
            let angles = block.angles().unwrap_or(Vec3::ZERO);
            let brush = block.model_index().is_some();
            entities.insert_at(index as EntityId, &classname);
            if let Some(entity) = entities.get_mut(index as EntityId) {
                entity.origin = origin;
                entity.angles = angles;
                entity.solid = entity_solid(&classname);
                entity.movetype = if brush { MOVETYPE_PUSH } else { 0 };
            }
        }

        let origin = map.first_spawn().ok_or(GameError::NoSpawn)?;
        let angle = map
            .spawns()
            .first()
            .and_then(|entity| entity.get("angle"))
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(0.0);
        let player = Player::spawn(&mut entities, origin + Vec3::new(0.0, 0.0, 1.0), angle);

        let collision = map.collision().clone();

        // Build door state for every solid brush door.
        let mut doors = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            let cn = block.classname();
            if cn != "func_door" && cn != "func_door_rotating" && cn != "func_water" {
                continue;
            }
            let door = build_door(index as EntityId, block, &collision);
            doors.push(door);
        }

        // trigger_auto with SF_TRIGGER_AUTO (spawnflags & 1) fires on map start.
        let mut pending = Vec::new();
        for block in blocks.iter() {
            if block.classname() == "trigger_auto" && block.spawn_flags() & 1 != 0 {
                if let Some(target) = block.get("target") {
                    let delay: f32 = block
                        .get("delay")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0.0);
                    pending.push((delay as f64, target.to_string()));
                }
            }
        }

        Ok(Self {
            tick: 0,
            time: 0.0,
            map_name: map.name().to_string(),
            entities,
            player,
            collision,
            entity_blocks: blocks.to_vec(),
            doors,
            pending,
        })
    }

    /// Map this world runs.
    pub fn map_name(&self) -> &str {
        &self.map_name
    }

    /// Current tick number.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Simulated time in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Entity table.
    pub fn entities(&self) -> &EntityTable {
        &self.entities
    }

    /// Entity table, mutable.
    pub fn entities_mut(&mut self) -> &mut EntityTable {
        &mut self.entities
    }

    /// The player.
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// The player, mutable.
    pub fn player_mut(&mut self) -> &mut Player {
        &mut self.player
    }

    /// Collision world.
    pub fn collision(&self) -> &CollisionWorld {
        &self.collision
    }

    /// Player origin.
    pub fn player_origin(&self) -> Vec3 {
        self.player.state.origin
    }

    /// Runs one tick with `command`.
    pub fn run_tick(&mut self, mut command: Usercmd) -> TickReport {
        let dt = f64::from(command.msec) / 1000.0;

        // Process scheduled fires in time order.
        self.pending
            .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].0 <= self.time + 1e-9 {
                let target = self.pending.remove(i).1;
                self.fire_target(&target);
                self.pending
                    .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                i = 0;
            } else {
                i += 1;
            }
        }

        // Advance doors.
        let now = self.time;
        for door in self.doors.iter_mut() {
            door.tick(now, dt);
        }

        // Sync door positions into the collision world and entity table.
        for door in &self.doors {
            for pe in self.collision.entities.iter_mut() {
                if pe.info == door.entity_id as i32 {
                    pe.origin = door.origin;
                    pe.angles = door.angles;
                }
            }
            if let Some(entity) = self.entities.get_mut(door.entity_id) {
                entity.origin = door.origin;
                entity.angles = door.angles;
            }
        }

        let mut report = TickReport {
            tick: self.tick,
            origin: self.player.state.origin,
            velocity: self.player.state.velocity,
            on_ground: self.player.state.on_ground,
            touched: Vec::new(),
        };

        if self.player.alive() {
            player_move(
                &self.player.params,
                &mut command,
                &mut self.player.state,
                &mut self.collision,
            );

            let mut touched: Vec<EntityId> = self
                .player
                .state
                .touched
                .iter()
                .filter_map(|touch| {
                    let index = usize::try_from(touch.ent).ok()?;
                    let info = self.collision.entities.get(index)?.info;
                    u32::try_from(info).ok()
                })
                .collect();
            touched.sort_unstable();
            touched.dedup();

            report.origin = self.player.state.origin;
            report.velocity = self.player.state.velocity;
            report.on_ground = self.player.state.on_ground;
            report.touched = touched;
        }

        self.player.sync(&mut self.entities);
        self.tick += 1;
        self.time += dt;
        report
    }

    /// Runs `ticks` frames.
    pub fn run(
        &mut self,
        ticks: usize,
        mut command: impl FnMut(&Game) -> Usercmd,
    ) -> Vec<TickReport> {
        let mut reports = Vec::with_capacity(ticks);
        for _ in 0..ticks {
            let cmd = command(self);
            reports.push(self.run_tick(cmd));
        }
        reports
    }

    fn fire_target(&mut self, name: &str) {
        // Collect matching entity indices first to avoid borrow issues.
        let mut to_activate: Vec<(usize, String)> = Vec::new();
        for (index, block) in self.entity_blocks.iter().enumerate() {
            if block.get("targetname") == Some(name) {
                to_activate.push((index, block.classname().to_string()));
            }
        }
        for (index, classname) in to_activate {
            match classname.as_str() {
                "func_door" | "func_door_rotating" | "func_water" => {
                    if let Some(door) = self
                        .doors
                        .iter_mut()
                        .find(|d| d.entity_id == index as EntityId)
                    {
                        door.activate(self.time);
                    }
                }
                "multi_manager" => {
                    // Schedule each target key with its delay.
                    if let Some(block) = self.entity_blocks.get(index) {
                        for (key, value) in block.keys() {
                            if key == "classname"
                                || key == "targetname"
                                || key == "origin"
                                || key == "angles"
                                || key == "model"
                                || key == "spawnflags"
                                || key == "target"
                            {
                                continue;
                            }
                            if let Ok(delay) = value.parse::<f32>() {
                                self.pending.push((self.time + delay as f64, key.clone()));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Default collision class the game library gives a class at spawn time.
fn entity_solid(classname: &str) -> Solid {
    match classname {
        "func_wall" | "func_wall_toggle" | "func_breakable" | "func_door"
        | "func_door_rotating" | "func_button" | "func_rot_button" | "func_train" | "func_plat"
        | "func_platrot" | "func_pushable" | "func_rotating" | "func_conveyor"
        | "func_tracktrain" | "func_water" => Solid::Bsp,
        "trigger_once"
        | "trigger_multiple"
        | "trigger_changelevel"
        | "trigger_hurt"
        | "trigger_push"
        | "trigger_teleport" => Solid::Trigger,
        "player" => Solid::Bbox,
        _ => Solid::Not,
    }
}

// ---------------------------------------------------------------------------
// Door state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct DoorState {
    entity_id: EntityId,
    is_rotating: bool,
    speed: f32,
    #[allow(dead_code)]
    movedir: Vec3, // translation direction (sliding) or rotation axis (rotating)
    pos1: Vec3,
    pos2: Vec3,
    ang1: Vec3,
    ang2: Vec3,
    wait: f32,
    no_auto_return: bool,
    state: i32, // 0 bottom, 1 top, 2 going up, 3 going down
    origin: Vec3,
    angles: Vec3,
    moving: bool,
    move_from_pos: Vec3,
    move_to_pos: Vec3,
    move_from_ang: Vec3,
    move_to_ang: Vec3,
    move_dur: f64,
    progress: f32,
    auto_close_at: Option<f64>,
}

impl DoorState {
    fn tick(&mut self, now: f64, dt: f64) {
        if !self.moving {
            if let Some(t) = self.auto_close_at {
                if now >= t {
                    self.auto_close_at = None;
                    self.start_close(now);
                }
            }
        }
        if self.moving {
            self.progress = (self.progress as f64 + dt / self.move_dur) as f32;
            if self.progress >= 1.0 {
                self.progress = 1.0;
                self.origin = self.move_to_pos;
                self.angles = self.move_to_ang;
                self.moving = false;
                if self.state == 2 {
                    self.state = 1;
                    if !self.no_auto_return && self.wait >= 0.0 {
                        self.auto_close_at = Some(now + self.wait as f64);
                    }
                } else {
                    self.state = 0;
                }
            } else {
                let t = self.progress;
                self.origin = self.move_from_pos + (self.move_to_pos - self.move_from_pos) * t;
                self.angles = self.move_from_ang + (self.move_to_ang - self.move_from_ang) * t;
            }
        }
    }

    fn start_open(&mut self, _now: f64) {
        self.move_from_pos = self.origin;
        self.move_to_pos = self.pos2;
        self.move_from_ang = self.angles;
        self.move_to_ang = self.ang2;
        let dist = if self.is_rotating {
            (self.ang2 - self.ang1).length() as f64
        } else {
            (self.pos2 - self.pos1).length() as f64
        };
        self.move_dur = (dist / self.speed as f64).max(0.001);
        self.progress = 0.0;
        self.moving = true;
        self.state = 2;
        self.auto_close_at = None;
    }

    fn start_close(&mut self, _now: f64) {
        self.move_from_pos = self.origin;
        self.move_to_pos = self.pos1;
        self.move_from_ang = self.angles;
        self.move_to_ang = self.ang1;
        let dist = if self.is_rotating {
            (self.ang1 - self.ang2).length() as f64
        } else {
            (self.pos1 - self.pos2).length() as f64
        };
        self.move_dur = (dist / self.speed as f64).max(0.001);
        self.progress = 0.0;
        self.moving = true;
        self.state = 3;
        self.auto_close_at = None;
    }

    fn activate(&mut self, now: f64) {
        if self.state == 0 {
            self.start_open(now);
        } else if self.no_auto_return && self.state == 1 {
            self.start_close(now);
        }
    }
}

fn parse_f32(s: Option<&str>, default: f32) -> f32 {
    s.and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn door_movedir(angle_str: Option<&str>) -> Vec3 {
    let a = angle_str.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    if a == -1.0 {
        return Vec3::new(0.0, 0.0, 1.0);
    }
    if a == -2.0 {
        return Vec3::new(0.0, 0.0, -1.0);
    }
    let rad = a.to_radians();
    let mut v = Vec3::new(rad.cos(), rad.sin(), 0.0);
    if v.x.abs() < 1e-6 {
        v.x = 0.0;
    }
    if v.y.abs() < 1e-6 {
        v.y = 0.0;
    }
    if v.z.abs() < 1e-6 {
        v.z = 0.0;
    }
    v
}

fn rotating_axis(block: &MapEntity) -> Vec3 {
    let mut axis = if block.spawn_flags() & 64 != 0 {
        Vec3::new(0.0, 0.0, 1.0)
    } else if block.spawn_flags() & 128 != 0 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    if block.spawn_flags() & 2 != 0 {
        axis = axis * -1.0;
    }
    axis
}

fn model_bounds(collision: &CollisionWorld, entity_id: EntityId) -> (Vec3, Vec3) {
    for pe in &collision.entities {
        if pe.info == entity_id as i32 {
            if let Some(mi) = pe.model {
                if let Some(m) = collision.models.get(mi) {
                    return m.bounds();
                }
            }
        }
    }
    (Vec3::ZERO, Vec3::ZERO)
}

fn build_door(entity_id: EntityId, block: &MapEntity, collision: &CollisionWorld) -> DoorState {
    let cn = block.classname();
    let is_rotating = cn == "func_door_rotating";
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let angles = block.angles().unwrap_or(Vec3::ZERO);
    let speed_raw = parse_f32(block.get("speed"), 100.0);
    let speed = if speed_raw == 0.0 { 100.0 } else { speed_raw };
    let lip = parse_f32(block.get("lip"), 0.0);
    let wait = parse_f32(block.get("wait"), 3.0);
    let sf = block.spawn_flags();
    let no_auto_return = sf & 32 != 0;
    let start_open = sf & 1 != 0;

    let (mins, maxs) = model_bounds(collision, entity_id);
    let size = maxs - mins;

    if is_rotating {
        let axis = rotating_axis(block);
        let distance = parse_f32(block.get("distance"), 90.0);
        let movedir = axis;
        let ang2 = angles + movedir * distance;
        let mut ang1 = angles;
        let mut ang2f = ang2;
        let mut cur_origin = origin;
        let mut cur_angles = angles;
        if start_open {
            cur_origin = origin;
            cur_angles = ang2;
            let tmp = ang1;
            ang1 = ang2;
            ang2f = tmp;
        }

        DoorState {
            entity_id,
            is_rotating: true,
            speed,
            movedir,
            pos1: origin,
            pos2: origin,
            ang1,
            ang2: ang2f,
            wait,
            no_auto_return,
            state: 0,
            origin: cur_origin,
            angles: cur_angles,
            moving: false,
            move_from_pos: cur_origin,
            move_to_pos: cur_origin,
            move_from_ang: cur_angles,
            move_to_ang: cur_angles,
            move_dur: 0.0,
            progress: 0.0,
            auto_close_at: None,
        }
    } else {
        let movedir = door_movedir(block.get("angle"));
        let dist = (movedir.x.abs() * (size.x - 2.0)
            + movedir.y.abs() * (size.y - 2.0)
            + movedir.z.abs() * (size.z - 2.0)
            - lip)
            .max(0.0);
        let open = origin + movedir * dist;
        let mut pos1 = origin;
        let mut pos2 = open;
        let mut cur_origin = origin;
        if start_open {
            cur_origin = open;
            let tmp = pos1;
            pos1 = open;
            pos2 = tmp;
        }
        DoorState {
            entity_id,
            is_rotating: false,
            speed,
            movedir,
            pos1,
            pos2,
            ang1: Vec3::ZERO,
            ang2: Vec3::ZERO,
            wait,
            no_auto_return,
            state: 0,
            origin: cur_origin,
            angles: Vec3::ZERO,
            moving: false,
            move_from_pos: cur_origin,
            move_to_pos: cur_origin,
            move_from_ang: Vec3::ZERO,
            move_to_ang: Vec3::ZERO,
            move_dur: 0.0,
            progress: 0.0,
            auto_close_at: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_collision_defaults() {
        assert_eq!(entity_solid("func_door"), Solid::Bsp);
        assert_eq!(entity_solid("trigger_once"), Solid::Trigger);
        assert_eq!(entity_solid("monster_scientist"), Solid::Not);
    }

    #[test]
    fn door_movedir_from_angle() {
        assert_eq!(door_movedir(Some("270")), Vec3::new(0.0, -1.0, 0.0));
        assert_eq!(door_movedir(Some("-1")), Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(door_movedir(Some("-2")), Vec3::new(0.0, 0.0, -1.0));
    }
}
