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
    buttons: Vec<ButtonState>,
    triggers: Vec<TriggerState>,
    hurt_triggers: Vec<HurtTriggerState>,
    push_triggers: Vec<PushTriggerState>,
    items: Vec<ItemState>,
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
            if cn != "func_door" && cn != "func_water" {
                continue;
            }
            let door = build_door(index as EntityId, block, &collision);
            doors.push(door);
        }

        // Build button state for every func_button brush.
        let mut buttons = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            if block.classname() != "func_button" {
                continue;
            }
            let button = build_button(index as EntityId, block, &collision);
            buttons.push(button);
        }

        // Build item state for pickup entities.
        let mut items = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            let cn = block.classname();
            if cn == "item_healthkit" || cn == "item_battery" {
                let item = build_item(index as EntityId, block, cn);
                items.push(item);
            }
        }

        // Build hurt trigger state.
        let mut hurt_triggers = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            if block.classname() != "trigger_hurt" {
                continue;
            }
            let bsp = map.bsp();
            if let Some(trigger) = build_hurt_trigger(index as EntityId, block, bsp) {
                hurt_triggers.push(trigger);
            }
        }

        // Build push trigger state.
        let mut push_triggers = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            if block.classname() != "trigger_push" {
                continue;
            }
            let bsp = map.bsp();
            if let Some(trigger) = build_push_trigger(index as EntityId, block, bsp) {
                push_triggers.push(trigger);
            }
        }

        // Build trigger state for trigger_once / trigger_multiple brushes.
        let mut triggers = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index == 0 {
                continue;
            }
            let cn = block.classname();
            if cn != "trigger_once" && cn != "trigger_multiple" {
                continue;
            }
            let bsp = map.bsp();
            if let Some(trigger) = build_trigger(index as EntityId, block, bsp) {
                triggers.push(trigger);
            }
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
            buttons,
            triggers,
            hurt_triggers,
            push_triggers,
            items,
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

    /// Entity id of the sliding door with the given target name.
    pub fn door_entity_id(&self, targetname: &str) -> Option<EntityId> {
        for (index, block) in self.entity_blocks.iter().enumerate() {
            if (block.classname() == "func_door" || block.classname() == "func_water")
                && block.get("targetname") == Some(targetname)
            {
                return Some(index as EntityId);
            }
        }
        None
    }

    /// Entity ids of all func_button brushes.
    pub fn button_ids(&self) -> Vec<EntityId> {
        self.buttons.iter().map(|b| b.entity_id).collect()
    }

    /// Presses the button with the given entity id, if it exists.
    pub fn press_button(&mut self, entity_id: EntityId) {
        if let Some(button) = self.buttons.iter_mut().find(|b| b.entity_id == entity_id) {
            button.activate(self.time, &mut self.pending);
        }
    }

    /// Entity ids of all trigger brushes.
    pub fn trigger_ids(&self) -> Vec<EntityId> {
        self.triggers.iter().map(|t| t.entity_id).collect()
    }

    /// Entity ids of all pickup items.
    pub fn item_ids(&self) -> Vec<EntityId> {
        self.items.iter().map(|item| item.entity_id).collect()
    }

    /// Entity ids of all hurt triggers.
    pub fn hurt_trigger_ids(&self) -> Vec<EntityId> {
        self.hurt_triggers.iter().map(|t| t.entity_id).collect()
    }

    /// Entity ids of all push triggers.
    pub fn push_trigger_ids(&self) -> Vec<EntityId> {
        self.push_triggers.iter().map(|t| t.entity_id).collect()
    }

    /// Center of a hurt trigger's volume.
    pub fn hurt_trigger_center(&self, id: EntityId) -> Option<Vec3> {
        self.hurt_triggers
            .iter()
            .find(|t| t.entity_id == id)
            .map(|t| t.origin + (t.mins + t.maxs) * 0.5)
    }

    /// Center of a push trigger's volume.
    pub fn push_trigger_center(&self, id: EntityId) -> Option<Vec3> {
        self.push_triggers
            .iter()
            .find(|t| t.entity_id == id)
            .map(|t| t.origin + (t.mins + t.maxs) * 0.5)
    }

    /// Scheduled target events.
    pub fn pending(&self) -> &[(f64, String)] {
        &self.pending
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

        // Advance buttons.
        for button in self.buttons.iter_mut() {
            button.tick(now, dt, &mut self.pending);
        }

        // Sync button positions into the collision world and entity table.
        for button in &self.buttons {
            for pe in self.collision.entities.iter_mut() {
                if pe.info == button.entity_id as i32 {
                    pe.origin = button.origin;
                    pe.angles = button.angles;
                }
            }
            if let Some(entity) = self.entities.get_mut(button.entity_id) {
                entity.origin = button.origin;
                entity.angles = button.angles;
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

            // Process triggers whose volume contains the player.
            let player_origin = self.player.state.origin;
            let now = self.time;
            let mut to_remove: Vec<EntityId> = Vec::new();
            for trigger in self.triggers.iter_mut() {
                if trigger.removed {
                    continue;
                }
                if now < trigger.next_fire_at {
                    continue;
                }
                // Transform the player origin into the trigger's local space.
                let local = if trigger.angles == Vec3::ZERO {
                    player_origin - trigger.origin
                } else {
                    // Inverse yaw rotation (Z axis) for simplicity.
                    let yaw = -trigger.angles.y.to_radians();
                    let (s, c) = (yaw.sin(), yaw.cos());
                    let d = player_origin - trigger.origin;
                    Vec3::new(d.x * c - d.y * s, d.x * s + d.y * c, d.z)
                };
                if local.x < trigger.mins.x
                    || local.y < trigger.mins.y
                    || local.z < trigger.mins.z
                    || local.x > trigger.maxs.x
                    || local.y > trigger.maxs.y
                    || local.z > trigger.maxs.z
                {
                    continue;
                }
                if let Some(target) = trigger.target.clone() {
                    self.pending.push((now + f64::from(trigger.delay), target));
                }
                if trigger.once {
                    trigger.removed = true;
                    to_remove.push(trigger.entity_id);
                } else {
                    trigger.next_fire_at = now + f64::from(trigger.wait);
                }
            }
            for id in &to_remove {
                self.collision.entities.retain(|pe| pe.info != *id as i32);
                self.entities.remove(*id);
            }

            // Process pickup items whose volume overlaps the player.
            let player_origin = self.player.state.origin;
            let mut picked: Vec<EntityId> = Vec::new();
            for item in self.items.iter_mut() {
                if item.removed {
                    continue;
                }
                let pmin = player_origin + Vec3::new(-16.0, -16.0, 0.0);
                let pmax = player_origin + Vec3::new(16.0, 16.0, 72.0);
                let imin = item.origin + item.mins;
                let imax = item.origin + item.maxs;
                if pmax.x < imin.x
                    || pmin.x > imax.x
                    || pmax.y < imin.y
                    || pmin.y > imax.y
                    || pmax.z < imin.z
                    || pmin.z > imax.z
                {
                    continue;
                }
                let mut took = false;
                match item.kind.as_str() {
                    "item_healthkit" if self.player.health < 100.0 => {
                        self.player.health = (self.player.health + 15.0).min(100.0);
                        took = true;
                    }
                    "item_battery" if self.player.armor < 100.0 => {
                        self.player.armor = (self.player.armor + 15.0).min(100.0);
                        took = true;
                    }
                    _ => {}
                }
                if took {
                    item.removed = true;
                    picked.push(item.entity_id);
                }
            }
            for id in &picked {
                self.entities.remove(*id);
            }

            // Process hurt triggers.
            let player_origin = self.player.state.origin;
            let now = self.time;
            let hurt_remove: Vec<EntityId> = Vec::new();
            let mut hurt_targets: Vec<String> = Vec::new();
            for trigger in self.hurt_triggers.iter_mut() {
                if trigger.removed {
                    continue;
                }
                let local = if trigger.angles == Vec3::ZERO {
                    player_origin - trigger.origin
                } else {
                    let yaw = -trigger.angles.y.to_radians();
                    let (s, c) = (yaw.sin(), yaw.cos());
                    let d = player_origin - trigger.origin;
                    Vec3::new(d.x * c - d.y * s, d.x * s + d.y * c, d.z)
                };
                if local.x < trigger.mins.x
                    || local.y < trigger.mins.y
                    || local.z < trigger.mins.z
                    || local.x > trigger.maxs.x
                    || local.y > trigger.maxs.y
                    || local.z > trigger.maxs.z
                {
                    continue;
                }
                if now < trigger.dmgtime {
                    continue;
                }
                let fldmg = trigger.dmg * 0.5;
                if fldmg < 0.0 {
                    self.player.health = (self.player.health - fldmg).min(100.0);
                } else {
                    self.player.health = (self.player.health - fldmg).max(0.0);
                }
                trigger.dmgtime = now + 0.5;
                if let Some(target) = trigger.target.clone() {
                    hurt_targets.push(target);
                    if trigger.target_once {
                        trigger.target = None;
                    }
                }
            }
            for target in hurt_targets {
                self.fire_target(&target);
            }

            // Process push triggers.
            let mut push_remove: Vec<EntityId> = Vec::new();
            for trigger in self.push_triggers.iter_mut() {
                if trigger.removed {
                    continue;
                }
                let local = if trigger.angles == Vec3::ZERO {
                    player_origin - trigger.origin
                } else {
                    let yaw = -trigger.angles.y.to_radians();
                    let (s, c) = (yaw.sin(), yaw.cos());
                    let d = player_origin - trigger.origin;
                    Vec3::new(d.x * c - d.y * s, d.x * s + d.y * c, d.z)
                };
                if local.x < trigger.mins.x
                    || local.y < trigger.mins.y
                    || local.z < trigger.mins.z
                    || local.x > trigger.maxs.x
                    || local.y > trigger.maxs.y
                    || local.z > trigger.maxs.z
                {
                    continue;
                }
                if trigger.once {
                    self.player.state.velocity += trigger.movedir * trigger.speed;
                    if self.player.state.velocity.z > 0.0 {
                        self.player.state.flags &= !hl_physics::state::FL_ONGROUND;
                    }
                    trigger.removed = true;
                    push_remove.push(trigger.entity_id);
                } else {
                    self.player.state.base_velocity = trigger.movedir * trigger.speed;
                }
            }
            for id in &push_remove {
                self.entities.remove(*id);
            }
            let _ = hurt_remove;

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
                "func_door" | "func_water" => {
                    if let Some(door) = self
                        .doors
                        .iter_mut()
                        .find(|d| d.entity_id == index as EntityId)
                    {
                        door.activate(self.time);
                    }
                }
                "func_button" => {
                    if let Some(button) = self
                        .buttons
                        .iter_mut()
                        .find(|b| b.entity_id == index as EntityId)
                    {
                        button.activate(self.time, &mut self.pending);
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
        | "trigger_teleport"
        | "item_healthkit"
        | "item_battery"
        | "item_suit" => Solid::Trigger,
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
    speed: f32,
    pos1: Vec3,
    pos2: Vec3,
    wait: f32,
    no_auto_return: bool,
    state: i32, // 0 bottom, 1 top, 2 going up, 3 going down
    origin: Vec3,
    angles: Vec3,
    moving: bool,
    move_from_pos: Vec3,
    move_to_pos: Vec3,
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
            }
        }
    }

    fn start_open(&mut self, _now: f64) {
        self.move_from_pos = self.origin;
        self.move_to_pos = self.pos2;
        let dist = (self.pos2 - self.pos1).length() as f64;
        self.move_dur = (dist / self.speed as f64).max(0.001);
        self.progress = 0.0;
        self.moving = true;
        self.state = 2;
        self.auto_close_at = None;
    }

    fn start_close(&mut self, _now: f64) {
        self.move_from_pos = self.origin;
        self.move_to_pos = self.pos1;
        let dist = (self.pos1 - self.pos2).length() as f64;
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
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let speed_raw = parse_f32(block.get("speed"), 100.0);
    let speed = if speed_raw == 0.0 { 100.0 } else { speed_raw };
    let lip = parse_f32(block.get("lip"), 0.0);
    let wait = parse_f32(block.get("wait"), 3.0);
    let sf = block.spawn_flags();
    let no_auto_return = sf & 32 != 0;
    let start_open = sf & 1 != 0;

    let (mins, maxs) = model_bounds(collision, entity_id);
    let size = maxs - mins;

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
        speed,
        pos1,
        pos2,
        wait,
        no_auto_return,
        state: 0,
        origin: cur_origin,
        angles: Vec3::ZERO,
        moving: false,
        move_from_pos: cur_origin,
        move_to_pos: cur_origin,
        move_dur: 0.0,
        progress: 0.0,
        auto_close_at: None,
    }
}

// ---------------------------------------------------------------------------
// Trigger state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TriggerState {
    entity_id: EntityId,
    target: Option<String>,
    delay: f32,
    wait: f32,
    once: bool,
    next_fire_at: f64,
    removed: bool,
    origin: Vec3,
    angles: Vec3,
    mins: Vec3,
    maxs: Vec3,
}

fn model_bounds_bsp(bsp: &hl_formats::bsp::Bsp, block: &MapEntity) -> (Vec3, Vec3) {
    if let Some(number) = block.model_index() {
        bsp.models()
            .ok()
            .and_then(|models| models.get(number).copied())
            .map(|m| (m.mins, m.maxs))
            .unwrap_or((Vec3::ZERO, Vec3::ZERO))
    } else {
        (Vec3::ZERO, Vec3::ZERO)
    }
}

fn build_trigger(
    entity_id: EntityId,
    block: &MapEntity,
    bsp: &hl_formats::bsp::Bsp,
) -> Option<TriggerState> {
    let target = block.get("target").map(str::to_string)?;
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let angles = block.angles().unwrap_or(Vec3::ZERO);
    let (mins, maxs) = model_bounds_bsp(bsp, block);
    let delay = parse_f32(block.get("delay"), 0.0);
    let cn = block.classname();
    let once = cn == "trigger_once";
    let wait = if once {
        -1.0
    } else {
        let w = parse_f32(block.get("wait"), 0.2);
        if w <= 0.0 { 0.2 } else { w }
    };
    Some(TriggerState {
        entity_id,
        target: Some(target),
        delay,
        wait,
        once,
        next_fire_at: 0.0,
        removed: false,
        origin,
        angles,
        mins,
        maxs,
    })
}

// ---------------------------------------------------------------------------
// Item state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ItemState {
    entity_id: EntityId,
    kind: String,
    origin: Vec3,
    mins: Vec3,
    maxs: Vec3,
    removed: bool,
}

fn build_item(entity_id: EntityId, block: &MapEntity, kind: &str) -> ItemState {
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    // GoldSrc items use a fixed 32x32x16 box.
    ItemState {
        entity_id,
        kind: kind.to_string(),
        origin,
        mins: Vec3::new(-16.0, -16.0, 0.0),
        maxs: Vec3::new(16.0, 16.0, 16.0),
        removed: false,
    }
}

// ---------------------------------------------------------------------------
// Hurt trigger state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct HurtTriggerState {
    entity_id: EntityId,
    origin: Vec3,
    angles: Vec3,
    mins: Vec3,
    maxs: Vec3,
    dmg: f32,
    target: Option<String>,
    target_once: bool,
    dmgtime: f64,
    removed: bool,
}

fn build_hurt_trigger(
    entity_id: EntityId,
    block: &MapEntity,
    bsp: &hl_formats::bsp::Bsp,
) -> Option<HurtTriggerState> {
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let angles = block.angles().unwrap_or(Vec3::ZERO);
    let (mins, maxs) = model_bounds_bsp(bsp, block);
    let dmg = parse_f32(block.get("dmg"), 10.0);
    let target = block.get("target").map(str::to_string);
    let target_once = block.spawn_flags() & 1 != 0;
    Some(HurtTriggerState {
        entity_id,
        origin,
        angles,
        mins,
        maxs,
        dmg,
        target,
        target_once,
        dmgtime: 0.0,
        removed: false,
    })
}

// ---------------------------------------------------------------------------
// Push trigger state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct PushTriggerState {
    entity_id: EntityId,
    origin: Vec3,
    angles: Vec3,
    mins: Vec3,
    maxs: Vec3,
    speed: f32,
    movedir: Vec3,
    once: bool,
    removed: bool,
}

fn build_push_trigger(
    entity_id: EntityId,
    block: &MapEntity,
    bsp: &hl_formats::bsp::Bsp,
) -> Option<PushTriggerState> {
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let angles = block.angles().unwrap_or(Vec3::ZERO);
    let (mins, maxs) = model_bounds_bsp(bsp, block);
    let speed_raw = parse_f32(block.get("speed"), 100.0);
    let speed = if speed_raw == 0.0 { 100.0 } else { speed_raw };
    let movedir = if angles == Vec3::ZERO {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        let yaw = angles.y.to_radians();
        Vec3::new(yaw.cos(), yaw.sin(), 0.0)
    };
    let once = block.spawn_flags() & 4 != 0; // SF_TRIG_PUSH_ONCE
    Some(PushTriggerState {
        entity_id,
        origin,
        angles,
        mins,
        maxs,
        speed,
        movedir,
        once,
        removed: false,
    })
}

// ---------------------------------------------------------------------------
// Button state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ButtonState {
    entity_id: EntityId,
    speed: f32,
    pos1: Vec3,
    pos2: Vec3,
    wait: f32,
    delay: f32,
    target: Option<String>,
    stay_pushed: bool,
    state: i32, // 0 bottom, 1 top, 2 going up, 3 going down
    origin: Vec3,
    moving: bool,
    move_from_pos: Vec3,
    move_to_pos: Vec3,
    move_dur: f64,
    progress: f32,
    auto_return_at: Option<f64>,
    angles: Vec3,
}

impl ButtonState {
    fn tick(&mut self, now: f64, dt: f64, pending: &mut Vec<(f64, String)>) {
        if !self.moving {
            if let Some(t) = self.auto_return_at {
                if now >= t {
                    self.auto_return_at = None;
                    self.start_return();
                }
            }
        }
        if self.moving {
            self.progress = (self.progress as f64 + dt / self.move_dur) as f32;
            if self.progress >= 1.0 {
                self.progress = 1.0;
                self.origin = self.move_to_pos;
                self.moving = false;
                if self.state == 2 {
                    self.state = 1;
                    if let Some(target) = &self.target {
                        pending.push((now + self.delay as f64, target.clone()));
                    }
                    if !self.stay_pushed && self.wait >= 0.0 {
                        self.auto_return_at = Some(now + self.wait as f64);
                    }
                } else {
                    self.state = 0;
                }
            } else {
                let t = self.progress;
                self.origin = self.move_from_pos + (self.move_to_pos - self.move_from_pos) * t;
            }
        }
    }

    fn start_move(&mut self, to: Vec3, _now: f64) {
        self.move_from_pos = self.origin;
        self.move_to_pos = to;
        let dist = (to - self.origin).length() as f64;
        self.move_dur = (dist / self.speed as f64).max(0.001);
        self.progress = 0.0;
        self.moving = true;
    }

    fn start_return(&mut self) {
        self.state = 3;
        self.move_from_pos = self.origin;
        self.move_to_pos = self.pos1;
        let dist = (self.pos1 - self.origin).length() as f64;
        self.move_dur = (dist / self.speed as f64).max(0.001);
        self.progress = 0.0;
        self.moving = true;
    }

    fn activate(&mut self, now: f64, pending: &mut Vec<(f64, String)>) {
        if self.state == 2 || self.state == 3 {
            return;
        }
        if self.state == 1 {
            if self.stay_pushed {
                return;
            }
            self.start_return();
            return;
        }
        // At bottom.
        if (self.pos2 - self.pos1).length() < 1e-6 {
            // Non-moving button: fire immediately.
            if let Some(target) = &self.target {
                pending.push((now + self.delay as f64, target.clone()));
            }
            if !self.stay_pushed {
                // nothing to return
            }
            self.state = if self.stay_pushed { 1 } else { 0 };
            return;
        }
        self.state = 2;
        self.start_move(self.pos2, now);
    }
}

fn build_button(entity_id: EntityId, block: &MapEntity, collision: &CollisionWorld) -> ButtonState {
    let origin = block.origin().unwrap_or(Vec3::ZERO);
    let angles = block.angles().unwrap_or(Vec3::ZERO);
    let speed_raw = parse_f32(block.get("speed"), 40.0);
    let speed = if speed_raw == 0.0 { 40.0 } else { speed_raw };
    let lip = parse_f32(block.get("lip"), 4.0);
    let wait_raw = parse_f32(block.get("wait"), 1.0);
    let stay_pushed = wait_raw < 0.0;
    let wait = if wait_raw < 0.0 { 1.0 } else { wait_raw };
    let delay = parse_f32(block.get("delay"), 0.0);
    let target = block.get("target").map(str::to_string);
    let sf = block.spawn_flags();

    let (mins, maxs) = model_bounds(collision, entity_id);
    let size = maxs - mins;

    let movedir = door_movedir(block.get("angle"));
    let mut dist = movedir.x.abs() * (size.x - 2.0)
        + movedir.y.abs() * (size.y - 2.0)
        + movedir.z.abs() * (size.z - 2.0)
        - lip;
    if dist < 0.0 {
        dist = 0.0;
    }
    if sf & 1 != 0 {
        dist = 0.0;
    }
    let open = origin + movedir * dist;
    let pos1 = origin;
    let mut pos2 = open;
    if dist < 1.0 {
        pos2 = pos1;
    }

    ButtonState {
        entity_id,
        speed,
        pos1,
        pos2,
        wait,
        delay,
        target,
        stay_pushed,
        state: 0,
        origin: pos1,
        angles,
        moving: false,
        move_from_pos: pos1,
        move_to_pos: pos1,
        move_dur: 0.0,
        progress: 0.0,
        auto_return_at: None,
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
