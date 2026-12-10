//! Game world: entities from a map, a player, and one deterministic frame.
//!
//! This is the first Rust game loop. It does exactly three things per tick:
//!
//! 1. runs the player through `hl_physics::player_move` with the map's
//!    collision world;
//! 2. copies the resulting state into the player entity;
//! 3. reports the entities that were touched, translated from collision
//!    indices to game entity ids.
//!
//! Entity thinking, doors, triggers, AI, weapons and damage are **not**
//! implemented. The loop is honest about it: a map loads, the player spawns,
//! collides and moves, and nothing else happens yet.
//!
//! Time is a tick counter. `msec` comes with each command, as in the server.

use core::fmt;

use hl_engine::Map;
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
}

impl Game {
    /// Builds the world from a loaded map.
    ///
    /// Every entity block becomes an entity with the same id as its block
    /// index, so a collision entity's `info` maps straight to a game entity.
    /// The player spawns at the first player start.
    pub fn new(map: &Map) -> Result<Self, GameError> {
        let mut entities = EntityTable::new();
        for (index, block) in map.entities().iter().enumerate() {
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

        Ok(Self {
            tick: 0,
            time: 0.0,
            map_name: map.name().to_string(),
            entities,
            player,
            collision: map.collision().clone(),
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
        self.time += f64::from(command.msec) / 1000.0;
        report
    }

    /// Runs `ticks` frames. `command` is rebuilt for every tick so the caller
    /// can follow the player state (bunny hop, for example).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_collision_defaults() {
        assert_eq!(entity_solid("func_door"), Solid::Bsp);
        assert_eq!(entity_solid("trigger_once"), Solid::Trigger);
        assert_eq!(entity_solid("monster_scientist"), Solid::Not);
    }
}
