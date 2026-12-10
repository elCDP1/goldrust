//! Player entity and its movement state.
//!
//! The player owns a [`PlayerState`] from `hl-physics` and the movement
//! parameters of a Half-Life 1 listen server. Movement itself is
//! [`hl_physics::player_move`]; this module never reimplements `PM_Move`.
//!
//! The box and the view offset are the standing hull of the original
//! (`VEC_HULL`, `VEC_VIEW`). Ducking changes the hull inside the physics step,
//! so the entity box here is only the default.

use hl_math::Vec3;
use hl_physics::state::{MOVETYPE_WALK, PlayerState};
use hl_physics::{MoveParams, Usercmd};

use crate::entity::{EntityId, EntityTable, make_player};

/// One player.
#[derive(Clone, Debug)]
pub struct Player {
    /// Entity that represents the player in the table.
    pub entity: EntityId,
    /// Physics state used by `PM_Move`.
    pub state: PlayerState,
    /// Movement parameters for this server.
    pub params: MoveParams,
    /// Health points.
    pub health: f32,
    /// Armor points.
    pub armor: f32,
    /// Weapons the player owns, by class name.
    pub weapons: Vec<String>,
    /// Active weapon class name.
    pub active_weapon: Option<String>,
}

impl Player {
    /// Spawns the player entity and its physics state.
    pub fn spawn(table: &mut EntityTable, origin: Vec3, yaw: f32) -> Self {
        let entity = table.spawn_with("player", |entity| make_player(entity, origin, yaw));
        Self {
            entity,
            state: PlayerState {
                origin,
                angles: Vec3::new(0.0, yaw, 0.0),
                view_offset: Vec3::new(0.0, 0.0, 28.0),
                on_ground: -1,
                movetype: MOVETYPE_WALK,
                friction: 1.0,
                ..PlayerState::default()
            },
            params: MoveParams {
                max_speed: 320.0,
                ..MoveParams::default()
            },
            health: 100.0,
            armor: 0.0,
            weapons: Vec::new(),
            active_weapon: None,
        }
    }

    /// Builds one command for the next tick.
    pub fn command(&self, msec: i32, forward: f32, side: f32, up: f32, buttons: i32) -> Usercmd {
        Usercmd {
            view_angles: self.state.angles,
            forward_move: forward,
            side_move: side,
            up_move: up,
            buttons,
            msec,
        }
    }

    /// `true` while the player has health.
    pub fn alive(&self) -> bool {
        self.health > 0.0
    }

    /// Copies the physics state back into the entity.
    pub fn sync(&self, table: &mut EntityTable) {
        if let Some(entity) = table.get_mut(self.entity) {
            entity.origin = self.state.origin;
            entity.angles = self.state.angles;
            entity.flags = self.state.flags;
            entity.movetype = self.state.movetype;
            entity.health = self.health;
        }
    }
}
