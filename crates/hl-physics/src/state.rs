//! Player movement state shared by ducking, ladders, water and the step.
//!
//! `playermove_t` in the original is one large structure that every `PM_*`
//! function reads and writes. This module keeps the same fields in Rust so the
//! ported functions compose in the original order, without globals.
//!
//! Reference: `pm_defs.h` (`playermove_t`), `const.h` (flags and button bits).

use hl_math::Vec3;

use crate::TraceResult;
use crate::TraceWorld;
use crate::bsp::{PLAYER_HULL_MAXS, PLAYER_HULL_MINS};

pub use crate::{MOVETYPE_PUSH, MOVETYPE_WALK};

/// `IN_JUMP`: jump button.
pub const IN_JUMP: i32 = 1 << 1;
/// `IN_DUCK`: crouch button.
pub const IN_DUCK: i32 = 1 << 2;
/// `IN_FORWARD`.
pub const IN_FORWARD: i32 = 1 << 3;
/// `IN_BACK`.
pub const IN_BACK: i32 = 1 << 4;
/// `IN_USE`.
pub const IN_USE: i32 = 1 << 5;
/// `IN_MOVELEFT`.
pub const IN_MOVELEFT: i32 = 1 << 9;
/// `IN_MOVERIGHT`.
pub const IN_MOVERIGHT: i32 = 1 << 10;

/// `FL_ONGROUND`: resting on the ground.
pub const FL_ONGROUND: i32 = 1 << 9;
/// `FL_WATERJUMP`: jumping out of water.
pub const FL_WATERJUMP: i32 = 1 << 11;
/// `FL_FROZEN`: movement commands are ignored.
pub const FL_FROZEN: i32 = 1 << 12;
/// `FL_DUCKING`: fully crouched.
pub const FL_DUCKING: i32 = 1 << 14;
/// `FL_ONTRAIN`: the player controls a train.
pub const FL_ONTRAIN: i32 = 1 << 24;

/// `MOVETYPE_NONE`.
pub const MOVETYPE_NONE: i32 = 0;
/// `MOVETYPE_NOCLIP`.
pub const MOVETYPE_NOCLIP: i32 = 1;
/// `MOVETYPE_TOSS`.
pub const MOVETYPE_TOSS: i32 = 5;
/// `MOVETYPE_FLY`.
pub const MOVETYPE_FLY: i32 = 6;

/// One user command (`usercmd_t`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usercmd {
    pub view_angles: Vec3,
    pub forward_move: f32,
    pub side_move: f32,
    pub up_move: f32,
    pub buttons: i32,
    /// Command duration in milliseconds.
    pub msec: i32,
}

impl Default for Usercmd {
    fn default() -> Self {
        Self {
            view_angles: Vec3::ZERO,
            forward_move: 0.0,
            side_move: 0.0,
            up_move: 0.0,
            buttons: 0,
            msec: 100,
        }
    }
}

/// Mutable player state (`playermove_t` fields that physics touches).
#[derive(Clone, Debug)]
pub struct PlayerState {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub base_velocity: Vec3,
    /// Movement angles after roll and punch are applied (`pmove->angles`).
    pub angles: Vec3,
    /// Eye offset from the origin (`view_ofs`).
    pub view_offset: Vec3,
    pub punch_angle: Vec3,
    pub flags: i32,
    /// 0 standing, 1 ducking, 2 point, 3 large.
    pub use_hull: usize,
    /// Index of the entity under the player, `-1` when airborne.
    pub on_ground: i32,
    pub water_level: i32,
    pub water_type: i32,
    pub old_water_level: i32,
    pub water_jump_time: f32,
    /// `flDuckTime`, in milliseconds.
    pub duck_time: f32,
    pub in_duck: bool,
    pub old_buttons: i32,
    /// `pmove->gravity`, where zero means the `movevars` value.
    pub gravity: f32,
    /// Player friction multiplier (`pmove->friction`).
    pub friction: f32,
    pub dead: bool,
    pub movetype: i32,
    /// `flFallVelocity`: downward speed when leaving the ground.
    pub fall_velocity: f32,
    /// `movedir`: forced velocity while leaving the water.
    pub move_dir: Vec3,
    /// `iuser3`: the game blocks ducking.
    pub iuser3: bool,
    /// Touched entities of the current step (`touchindex`).
    pub touched: Vec<TraceResult>,
    /// Elapsed simulation time in seconds (`pmove->time`).
    pub time: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            angles: Vec3::ZERO,
            view_offset: Vec3::new(0.0, 0.0, 28.0),
            punch_angle: Vec3::ZERO,
            flags: 0,
            use_hull: 0,
            on_ground: -1,
            water_level: 0,
            water_type: crate::hull::CONTENTS_EMPTY,
            old_water_level: 0,
            water_jump_time: 0.0,
            duck_time: 0.0,
            in_duck: false,
            old_buttons: 0,
            gravity: 0.0,
            friction: 1.0,
            dead: false,
            movetype: MOVETYPE_WALK,
            fall_velocity: 0.0,
            move_dir: Vec3::ZERO,
            iuser3: false,
            touched: Vec::new(),
            time: 0.0,
        }
    }
}

impl PlayerState {
    /// `player_mins[usehull]`.
    #[inline]
    pub fn player_mins(&self) -> Vec3 {
        PLAYER_HULL_MINS[self.use_hull.min(3)]
    }

    /// `player_maxs[usehull]`.
    #[inline]
    pub fn player_maxs(&self) -> Vec3 {
        PLAYER_HULL_MAXS[self.use_hull.min(3)]
    }

    /// `player_mins[hull]` for the given hull, without changing the state.
    #[inline]
    pub fn hull_mins(hull: usize) -> Vec3 {
        PLAYER_HULL_MINS[hull.min(3)]
    }

    /// `player_maxs[hull]` for the given hull.
    #[inline]
    pub fn hull_maxs(hull: usize) -> Vec3 {
        PLAYER_HULL_MAXS[hull.min(3)]
    }

    /// `true` when `onground != -1`.
    #[inline]
    pub fn is_on_ground(&self) -> bool {
        self.on_ground != -1
    }

    /// `PM_InWater`.
    #[inline]
    pub fn in_water(&self) -> bool {
        self.water_level > 1
    }
}

/// Trace source that can also answer `PM_TestPlayerPosition` and follow the
/// player hull.
///
/// In the original, `pmove->usehull` is one field and every trace reads it.
/// Rust keeps the player state and the collision world separate, so
/// `set_use_hull` keeps them in step. A world that has only one hull can leave
/// the default no-op.
pub trait MoveWorld: TraceWorld {
    /// Mirrors `pmove->usehull` into the trace source.
    fn set_use_hull(&mut self, _hull: usize) {}

    fn stuck_at(&mut self, pos: Vec3) -> bool {
        let trace = self.player_trace(pos, pos, crate::PM_NORMAL, -1);
        trace.start_solid || trace.all_solid
    }
}

impl MoveWorld for crate::collision::CollisionWorld {
    fn set_use_hull(&mut self, hull: usize) {
        crate::collision::CollisionWorld::set_use_hull(self, hull);
    }
}

impl<T: MoveWorld + ?Sized> MoveWorld for &mut T {
    fn set_use_hull(&mut self, hull: usize) {
        (**self).set_use_hull(hull);
    }

    fn stuck_at(&mut self, pos: Vec3) -> bool {
        (**self).stuck_at(pos)
    }
}
