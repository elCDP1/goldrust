//! Server game logic: entities, players and the first headless frame loop.
//!
//! Milestone state: the entity table, the player entity, one tick of movement,
//! sliding brush doors (func_door), func_button (sliding, target firing),
//! trigger_auto and multi_manager target scheduling are implemented and
//! tested. Weapons, damage, AI, most triggers,
//! items and save/load are not; see `WORKSPACE.md` §6 for the honest list.
//!
//! The crate depends on `hl-engine` for the loaded map and on `hl-physics` for
//! movement. It does not duplicate either.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod entity;
pub mod game;
pub mod player;
pub mod session;

pub use entity::{Entity, EntityId, EntityTable, Solid, WORLD};
pub use game::{Game, GameError, TickReport};
pub use player::Player;
pub use session::{Session, SessionError};
