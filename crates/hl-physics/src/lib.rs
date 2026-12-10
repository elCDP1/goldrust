//! GoldSrc player physics core, ported from `pm_shared`.
//!
//! Ported units:
//!
//! - pure functions that do not need the world: velocity validation, clipping
//!   against planes, friction, ground and air acceleration, gravity, the
//!   bunny-jump cap, the duck spline and camera roll ([`lib`]);
//! - `PM_FlyMove` over the [`TraceWorld`] trait;
//! - `PM_RecursiveHullCheck` and `PM_HullPointContents` over BSP clip nodes,
//!   plus the six-plane box hull ([`hull`]);
//! - all four collision hulls of a BSP model, with hull 0 built from the node
//!   lump as `Mod_MakeHull0` does ([`bsp`]);
//! - `PM_PlayerTraceExt`, `PM_TestPlayerPosition`, `PM_PointContents` and
//!   `PM_TraceModel`: world plus bounding-box and brush entities, rotated brush
//!   models, entity ignore and trace flags ([`collision`]);
//! - `PM_WalkMove` with stair stepping ([`walk`]);
//! - `PM_InWater`, `PM_CheckWater` and `PM_WaterMove` ([`water`]);
//! - `PM_CatagorizePosition` ([`position`]);
//! - `PM_Ladder` and `PM_LadderMove` ([`ladder`]);
//! - `PM_Duck`, `PM_UnDuck`, `PM_FixPlayerCrouchStuck` and `PM_ReduceTimers`
//!   ([`duck`]);
//! - `PM_PlayerMove`, `PM_Jump`, `PM_AirMove`, `PM_Friction`, the water jump
//!   and the movement-type dispatch ([`player_move`]).
//!
//! Known limits, stated so they are not mistaken for parity:
//!
//! - `PM_CheckStuck` and its 54-offset nudge table are not ported, so a player
//!   spawned or teleported into a solid is not pushed out.
//! - Studio-model hitboxes (`PM_HullForStudio`) trace as bounding boxes.
//! - `SOLID_CUSTOM` entity sweeps are skipped; they need engine callbacks.
//! - Step sounds, water sounds, landing sounds, particles and `PM_StuckTouch`
//!   belong to the engine and game layers, not to this crate.
//! - No numeric comparison with the original exists yet: the unit tests and
//!   the real-map tests prove the code paths, not float parity.
//!
//! Behaviour references: `pm_shared.c` from hlsdk-portable and
//! `pm_trace.c`/`pm_shared` from Xash3D FWGS. The `MoveVars` defaults are
//! Half-Life 1 values (`sv_gravity 800`, `sv_friction 4`, and so on).
//!
//! No `unsafe` is used and no mechanic is changed: formulas and operation
//! order reproduce the original, including its rounding.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod bsp;
pub mod collision;
pub mod duck;
pub mod hull;
pub mod ladder;
pub mod player_move;
pub mod position;
pub mod scenario;
pub mod state;
pub mod walk;
pub mod water;

pub use bsp::{BspModel, BspWorld};
pub use collision::{CollisionWorld, PhysEntity};
pub use duck::{duck, reduce_timers, unduck};
pub use hull::{Hull, HullClipNode, HullPlane};
pub use ladder::{LadderMoveParams, LadderWorld, ladder_move};
pub use player_move::{MoveParams, MoveReport, player_move};
pub use position::categorize_position;
pub use state::{MoveWorld, PlayerState, Usercmd};
pub use walk::{WalkMoveParams, WalkMoveResult, WalkMoveState, walk_move};
pub use water::{
    CheckWaterParams, WaterCheck, WaterMoveParams, WaterMoveResult, WaterMoveState, check_water,
    in_water, water_move,
};

use hl_math::{Vec3, angle_vectors};

/// Threshold below which a velocity component is treated as zero
/// (`STOP_EPSILON` in the original).
pub const STOP_EPSILON: f32 = 0.1;

/// Maximum bunny-jump factor (`BUNNYJUMP_MAX_SPEED_FACTOR`).
pub const BUNNYJUMP_MAX_SPEED_FACTOR: f32 = 1.7;

/// Movement variables (`movevars_t` in the original).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveVars {
    pub gravity: f32,
    pub friction: f32,
    pub edge_friction: f32,
    pub stop_speed: f32,
    pub accelerate: f32,
    pub air_accelerate: f32,
    pub max_velocity: f32,
    pub step_size: f32,
    pub bounce: f32,
    pub roll_angle: f32,
    pub roll_speed: f32,
    pub spectator_max_speed: f32,
    pub water_accelerate: f32,
    pub water_friction: f32,
}

impl Default for MoveVars {
    fn default() -> Self {
        Self {
            gravity: 800.0,
            friction: 4.0,
            edge_friction: 2.0,
            stop_speed: 100.0,
            accelerate: 10.0,
            air_accelerate: 10.0,
            max_velocity: 2000.0,
            step_size: 18.0,
            bounce: 1.0,
            roll_angle: 0.0,
            roll_speed: 200.0,
            spectator_max_speed: 500.0,
            water_accelerate: 10.0,
            water_friction: 1.0,
        }
    }
}

/// Result of `PM_ClipVelocity`: corrected velocity and block type.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipResult {
    pub velocity: Vec3,
    /// The normal had a positive Z component: this is a floor.
    pub floor: bool,
    /// The normal had no Z component: this is a wall or step.
    pub wall: bool,
}

/// `PM_CheckVelocity` report, so the engine can log the same warnings without
/// printing from the physics code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckVelocityReport {
    pub nan_velocity: [bool; 3],
    pub nan_origin: [bool; 3],
    pub clamped: [bool; 3],
}

impl CheckVelocityReport {
    /// `true` when something had to be corrected.
    pub fn any(&self) -> bool {
        self.nan_velocity.iter().any(|v| *v)
            || self.nan_origin.iter().any(|v| *v)
            || self.clamped.iter().any(|v| *v)
    }
}

/// Clamps velocity to `max_velocity` and replaces NaN with zero, like
/// `PM_CheckVelocity`. Returns a report so the engine can log warnings.
pub fn check_velocity(
    velocity: &mut Vec3,
    origin: &mut Vec3,
    max_velocity: f32,
) -> CheckVelocityReport {
    let mut report = CheckVelocityReport::default();

    for i in 0..3 {
        if velocity[i].is_nan() {
            report.nan_velocity[i] = true;
            velocity[i] = 0.0;
        }
        if origin[i].is_nan() {
            report.nan_origin[i] = true;
            origin[i] = 0.0;
        }

        if velocity[i] > max_velocity {
            report.clamped[i] = true;
            velocity[i] = max_velocity;
        } else if velocity[i] < -max_velocity {
            report.clamped[i] = true;
            velocity[i] = -max_velocity;
        }
    }

    report
}

/// Slides velocity along a plane, like `PM_ClipVelocity`.
///
/// `overbounce` is the bounce factor: 1.0 slides without bounce, and
/// `1.0 + bounce * (1 - friction)` is used for a wall impact.
pub fn clip_velocity(input: Vec3, normal: Vec3, overbounce: f32) -> ClipResult {
    let angle = normal.z;

    let mut floor = false;
    let mut wall = false;
    if angle > 0.0 {
        floor = true;
    }
    if angle == 0.0 {
        wall = true;
    }

    let backoff = input.dot(normal) * overbounce;
    let mut velocity = Vec3::ZERO;
    for i in 0..3 {
        let change = normal[i] * backoff;
        let value = input[i] - change;
        velocity[i] = if value > -STOP_EPSILON && value < STOP_EPSILON {
            0.0
        } else {
            value
        };
    }

    ClipResult {
        velocity,
        floor,
        wall,
    }
}

/// `PM_Friction` parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrictionParams {
    pub on_ground: bool,
    pub frametime: f32,
    pub move_friction: f32,
    pub edge_friction: f32,
    pub stop_speed: f32,
    /// Per-player or trigger multiplier (`pmove->friction`).
    pub player_friction: f32,
    /// `trace.fraction` from the edge probe: 1.0 means an edge and enables
    /// `edge_friction`; any other value uses normal friction.
    pub edge_trace_fraction: f32,
    /// When non-zero, we are in a water jump and there is no friction.
    pub water_jump_time: f32,
}

impl Default for FrictionParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            on_ground: true,
            frametime: 0.1,
            move_friction: vars.friction,
            edge_friction: vars.edge_friction,
            stop_speed: vars.stop_speed,
            player_friction: 1.0,
            edge_trace_fraction: 0.0,
            water_jump_time: 0.0,
        }
    }
}

/// Applies ground friction, like `PM_Friction`.
///
/// The trace that decides whether we are on an edge happens outside; its
/// `fraction` is passed in so this function stays pure and testable.
pub fn friction(velocity: Vec3, params: &FrictionParams) -> Vec3 {
    if params.water_jump_time != 0.0 {
        return velocity;
    }

    let speed = velocity.length();
    if speed < 0.1 {
        return velocity;
    }

    let mut drop = 0.0;
    if params.on_ground {
        let mut friction_value = if params.edge_trace_fraction == 1.0 {
            params.move_friction * params.edge_friction
        } else {
            params.move_friction
        };
        friction_value *= params.player_friction;

        let control = if speed < params.stop_speed {
            params.stop_speed
        } else {
            speed
        };
        drop += control * friction_value * params.frametime;
    }

    let mut new_speed = speed - drop;
    if new_speed < 0.0 {
        new_speed = 0.0;
    }
    new_speed /= speed;

    Vec3::new(
        velocity.x * new_speed,
        velocity.y * new_speed,
        velocity.z * new_speed,
    )
}

/// `PM_Accelerate` parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccelerateParams {
    pub accel: f32,
    pub frametime: f32,
    pub friction: f32,
    pub dead: bool,
    pub water_jump_time: f32,
}

impl Default for AccelerateParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            accel: vars.accelerate,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        }
    }
}

/// Ground acceleration, like `PM_Accelerate`.
pub fn accelerate(velocity: Vec3, wishdir: Vec3, wishspeed: f32, params: AccelerateParams) -> Vec3 {
    if params.dead || params.water_jump_time != 0.0 {
        return velocity;
    }

    let current_speed = velocity.dot(wishdir);
    let add_speed = wishspeed - current_speed;
    if add_speed <= 0.0 {
        return velocity;
    }

    let mut accel_speed = params.accel * params.frametime * wishspeed * params.friction;
    if accel_speed > add_speed {
        accel_speed = add_speed;
    }

    velocity + wishdir * accel_speed
}

/// Air acceleration, like `PM_AirAccelerate`.
///
/// The original 30-unit cap is intentional: it is what makes air strafing
/// possible and it is part of the mechanic. Do not change it.
pub fn air_accelerate(
    velocity: Vec3,
    wishdir: Vec3,
    wishspeed: f32,
    params: AccelerateParams,
) -> Vec3 {
    if params.dead || params.water_jump_time != 0.0 {
        return velocity;
    }

    let wish_speed_capped = if wishspeed > 30.0 { 30.0 } else { wishspeed };
    let current_speed = velocity.dot(wishdir);
    let add_speed = wish_speed_capped - current_speed;
    if add_speed <= 0.0 {
        return velocity;
    }

    let mut accel_speed = params.accel * wishspeed * params.frametime * params.friction;
    if accel_speed > add_speed {
        accel_speed = add_speed;
    }

    velocity + wishdir * accel_speed
}

/// Gravity parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravityParams {
    pub gravity: f32,
    pub ent_gravity: f32,
    pub frametime: f32,
    pub max_velocity: f32,
}

impl Default for GravityParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            gravity: vars.gravity,
            ent_gravity: 1.0,
            frametime: 0.1,
            max_velocity: vars.max_velocity,
        }
    }
}

/// Result of applying gravity: velocity and consumed basevelocity Z.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GravityResult {
    pub velocity: Vec3,
    pub base_velocity_z: f32,
}

/// Applies full gravity, like `PM_AddGravity`.
pub fn add_gravity(velocity: Vec3, base_velocity_z: f32, params: &GravityParams) -> GravityResult {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * params.frametime;
    velocity.z += base_velocity_z * params.frametime;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);

    GravityResult {
        velocity,
        base_velocity_z: 0.0,
    }
}

/// Applies half gravity at the start of movement, like
/// `PM_AddCorrectGravity`. The 0.5 comes from the original and is not a bug.
pub fn add_correct_gravity(
    velocity: Vec3,
    base_velocity_z: f32,
    params: &GravityParams,
) -> GravityResult {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * 0.5 * params.frametime;
    velocity.z += base_velocity_z * params.frametime;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);

    GravityResult {
        velocity,
        base_velocity_z: 0.0,
    }
}

/// Applies the other half of gravity at the end of movement, like
/// `PM_FixupGravityVelocity`.
pub fn fixup_gravity_velocity(velocity: Vec3, params: &GravityParams) -> Vec3 {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * params.frametime * 0.5;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);
    velocity
}

/// Caps bunny-jump speed, like `PM_PreventMegaBunnyJumping`.
///
/// This is an original game mechanic: reproduce it exactly.
pub fn prevent_mega_bunny_jumping(velocity: Vec3, maxspeed: f32) -> Vec3 {
    let max_scaled_speed = BUNNYJUMP_MAX_SPEED_FACTOR * maxspeed;
    if max_scaled_speed <= 0.0 {
        return velocity;
    }

    let speed = velocity.length();
    if speed <= max_scaled_speed {
        return velocity;
    }

    let fraction = (max_scaled_speed / speed) * 0.65;
    velocity * fraction
}

/// Smoothing curve used by ducking, like `PM_SplineFraction`.
pub fn spline_fraction(value: f32, scale: f32) -> f32 {
    let value = scale * value;
    let value_squared = value * value;
    3.0 * value_squared - 2.0 * value_squared * value
}

/// Camera roll, like `PM_CalcRoll`.
pub fn calc_roll(angles: Vec3, velocity: Vec3, rollangle: f32, rollspeed: f32) -> f32 {
    let right = angle_vectors(angles).right;
    let side = velocity.dot(right);
    let sign = if side < 0.0 { -1.0 } else { 1.0 };
    let side = side.abs();

    let value = rollangle;
    let side = if side < rollspeed {
        side * value / rollspeed
    } else {
        value
    };

    side * sign
}

/// Decays the punch angle, like `PM_DropPunchAngle`.
pub fn drop_punch_angle(punchangle: Vec3, frametime: f32) -> Vec3 {
    let (direction, mut len) = punchangle.normalize();
    len -= (10.0 + len * 0.5) * frametime;
    len = if len > 0.0 { len } else { 0.0 };
    direction * len
}

/// Engine `MOVETYPE_WALK`.
pub const MOVETYPE_WALK: i32 = 3;
/// Engine `MOVETYPE_PUSH` (brush entities that move themselves).
pub const MOVETYPE_PUSH: i32 = 7;

/// Original `MAX_CLIP_PLANES`.
pub const MAX_CLIP_PLANES: usize = 5;

/// `PM_NORMAL`: ordinary trace against the world and solid entities.
pub const PM_NORMAL: i32 = 0x0000_0000;

/// Result of a player trace (`pmtrace_t` in the original).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceResult {
    /// The trace started and ended inside a solid.
    pub all_solid: bool,
    /// The start point was inside a solid.
    pub start_solid: bool,
    /// Fraction of the path completed, in `[0, 1]`.
    pub fraction: f32,
    /// Final trace position.
    pub end_pos: Vec3,
    /// Normal of the plane that was hit.
    pub plane_normal: Vec3,
    /// Hit group (studio models only).
    pub hit_group: i32,
    /// Index of the entity that was hit, `-1` for the world.
    pub ent: i32,
    /// Impact velocity stored when the touch is added.
    pub delta_velocity: Vec3,
}

impl Default for TraceResult {
    fn default() -> Self {
        Self {
            all_solid: false,
            start_solid: false,
            fraction: 1.0,
            end_pos: Vec3::ZERO,
            plane_normal: Vec3::ZERO,
            hit_group: 0,
            ent: -1,
            delta_velocity: Vec3::ZERO,
        }
    }
}

/// Source of traces against the world and entities.
///
/// In the original these operations live in `playermove_t`; separating them
/// into a trait lets physics be tested without the engine and lets a test
/// trace source replace the real one.
pub trait TraceWorld {
    /// Equivalent to `PM_PlayerTrace(start, end, flags, ignore_ent)`.
    fn player_trace(&mut self, start: Vec3, end: Vec3, flags: i32, ignore_ent: i32) -> TraceResult;

    /// Equivalent to `PM_PointContents(point, &truecont)`.
    ///
    /// Returns the contents and the true contents. A world with no water or
    /// special volumes reports empty space for both.
    fn point_contents(&mut self, _point: Vec3) -> (i32, i32) {
        (crate::hull::CONTENTS_EMPTY, crate::hull::CONTENTS_EMPTY)
    }
}

impl<T: TraceWorld + ?Sized> TraceWorld for &mut T {
    fn player_trace(&mut self, start: Vec3, end: Vec3, flags: i32, ignore_ent: i32) -> TraceResult {
        (**self).player_trace(start, end, flags, ignore_ent)
    }

    fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
        (**self).point_contents(point)
    }
}

/// Mutable state of `PM_FlyMove`.
pub struct FlyMoveState<'a> {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub frametime: f32,
    /// Player `movetype`.
    pub movetype: i32,
    /// `true` when `onground != -1`.
    pub on_ground: bool,
    /// Player friction multiplier (`pmove->friction`), not the global
    /// `movevars` friction.
    pub player_friction: f32,
    /// Global bounce (`movevars.bounce`).
    pub bounce: f32,
    /// Touch list, de-duplicated by entity.
    pub touched: &'a mut Vec<TraceResult>,
}

/// `PM_FlyMove` result: updated state and block mask.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyMoveResult {
    pub origin: Vec3,
    pub velocity: Vec3,
    /// `1` = floor, `2` = wall/step; the bits can combine.
    pub blocked: i32,
}

/// Adds a touch when the entity is not already in the list, like
/// `PM_AddToTouched`.
pub fn add_to_touched(
    touched: &mut Vec<TraceResult>,
    mut trace: TraceResult,
    impact_velocity: Vec3,
) -> bool {
    if touched.iter().any(|t| t.ent == trace.ent) {
        return false;
    }

    trace.delta_velocity = impact_velocity;
    touched.push(trace);
    true
}

/// Solid movement with sliding along multiple planes, like `PM_FlyMove`.
///
/// Reproduces the original operation order, including the four maximum
/// bounces, the single-plane special case in `MOVETYPE_WALK` and the stop at
/// edges. It does not change any mechanic.
pub fn fly_move(state: &mut FlyMoveState<'_>, world: &mut impl TraceWorld) -> FlyMoveResult {
    let numbumps = 4;
    let mut blocked = 0;
    let mut numplanes = 0usize;
    let mut planes = [Vec3::ZERO; MAX_CLIP_PLANES];

    let mut original_velocity = state.velocity;
    let primal_velocity = state.velocity;
    let mut velocity = state.velocity;

    let mut all_fraction = 0.0;
    let mut time_left = state.frametime;

    for _ in 0..numbumps {
        if velocity.x == 0.0 && velocity.y == 0.0 && velocity.z == 0.0 {
            break;
        }

        let end = Vec3::new(
            state.origin.x + time_left * velocity.x,
            state.origin.y + time_left * velocity.y,
            state.origin.z + time_left * velocity.z,
        );

        let trace = world.player_trace(state.origin, end, PM_NORMAL, -1);
        all_fraction += trace.fraction;

        if trace.all_solid {
            velocity = Vec3::ZERO;
            state.velocity = velocity;
            return FlyMoveResult {
                origin: state.origin,
                velocity,
                blocked: 4,
            };
        }

        if trace.fraction > 0.0 {
            state.origin = trace.end_pos;
            original_velocity = velocity;
            numplanes = 0;
        }

        if trace.fraction == 1.0 {
            break;
        }

        add_to_touched(state.touched, trace, velocity);

        if trace.plane_normal.z > 0.7 {
            blocked |= 1;
        }
        if trace.plane_normal.z == 0.0 {
            blocked |= 2;
        }

        time_left -= time_left * trace.fraction;

        if numplanes >= MAX_CLIP_PLANES {
            velocity = Vec3::ZERO;
            break;
        }

        planes[numplanes] = trace.plane_normal;
        numplanes += 1;

        if numplanes == 1
            && state.movetype == MOVETYPE_WALK
            && (!state.on_ground || state.player_friction != 1.0)
        {
            let plane = planes[0];
            let new_velocity = if plane.z > 0.7 {
                clip_velocity(original_velocity, plane, 1.0).velocity
            } else {
                let overbounce = 1.0 + state.bounce * (1.0 - state.player_friction);
                clip_velocity(original_velocity, plane, overbounce).velocity
            };
            velocity = new_velocity;
            original_velocity = new_velocity;
        } else {
            // Look for a plane that the velocity does not penetrate.
            let mut clipped = None;
            for i in 0..numplanes {
                let candidate = clip_velocity(original_velocity, planes[i], 1.0).velocity;
                let mut ok = true;
                for (j, plane) in planes.iter().enumerate().take(numplanes) {
                    if j != i && candidate.dot(*plane) < 0.0 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    clipped = Some(candidate);
                    break;
                }
            }

            match clipped {
                Some(candidate) => velocity = candidate,
                None => {
                    if numplanes != 2 {
                        velocity = Vec3::ZERO;
                        break;
                    }
                    let dir = planes[0].cross(planes[1]);
                    let d = dir.dot(velocity);
                    velocity = dir * d;
                }
            }

            if velocity.dot(primal_velocity) <= 0.0 {
                velocity = Vec3::ZERO;
                break;
            }
        }
    }

    if all_fraction == 0.0 {
        velocity = Vec3::ZERO;
    }

    state.velocity = velocity;
    FlyMoveResult {
        origin: state.origin,
        velocity,
        blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1.0e-4;

    fn assert_vec(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < EPS,
            "actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn clip_velocity_floor_removes_downward_component() {
        let result = clip_velocity(Vec3::new(10.0, 0.0, -10.0), Vec3::new(0.0, 0.0, 1.0), 1.0);
        assert_vec(result.velocity, Vec3::new(10.0, 0.0, 0.0));
        assert!(result.floor);
        assert!(!result.wall);
    }

    #[test]
    fn clip_velocity_wall_removes_into_wall_component() {
        let result = clip_velocity(Vec3::new(10.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1.0);
        assert_vec(result.velocity, Vec3::ZERO);
        assert!(!result.floor);
        assert!(result.wall);
    }

    #[test]
    fn clip_velocity_zeroes_tiny_components() {
        let result = clip_velocity(Vec3::new(0.05, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1.0);
        assert_vec(result.velocity, Vec3::ZERO);
    }

    #[test]
    fn check_velocity_replaces_nan_and_clamps() {
        let mut velocity = Vec3::new(f32::NAN, 5000.0, -5000.0);
        let mut origin = Vec3::new(0.0, f32::NAN, 0.0);
        let report = check_velocity(&mut velocity, &mut origin, 2000.0);

        assert_vec(velocity, Vec3::new(0.0, 2000.0, -2000.0));
        assert_vec(origin, Vec3::ZERO);
        assert!(report.nan_velocity[0]);
        assert!(report.nan_origin[1]);
        assert!(report.clamped[1]);
        assert!(report.clamped[2]);
        assert!(report.any());
    }

    #[test]
    fn accelerate_ground_caps_at_addspeed() {
        let velocity = Vec3::ZERO;
        let params = AccelerateParams {
            accel: 10.0,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        };
        let result = accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, params);
        assert_vec(result, Vec3::new(320.0, 0.0, 0.0));
    }

    #[test]
    fn accelerate_does_nothing_when_dead_or_waterjumping() {
        let velocity = Vec3::new(10.0, 0.0, 0.0);

        let dead = AccelerateParams {
            dead: true,
            ..AccelerateParams::default()
        };
        assert_vec(
            accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, dead),
            velocity,
        );

        let waterjump = AccelerateParams {
            water_jump_time: 100.0,
            ..AccelerateParams::default()
        };
        assert_vec(
            accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, waterjump),
            velocity,
        );
    }

    #[test]
    fn air_accelerate_caps_wishspeed_at_thirty() {
        let params = AccelerateParams {
            accel: 10.0,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        };
        let result = air_accelerate(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 320.0, params);
        assert_vec(result, Vec3::new(30.0, 0.0, 0.0));
    }

    #[test]
    fn friction_on_ground_slows_velocity() {
        let params = FrictionParams {
            on_ground: true,
            frametime: 0.1,
            move_friction: 4.0,
            edge_friction: 2.0,
            stop_speed: 100.0,
            player_friction: 1.0,
            edge_trace_fraction: 0.0,
            water_jump_time: 0.0,
        };
        let result = friction(Vec3::new(100.0, 0.0, 0.0), &params);
        assert_vec(result, Vec3::new(60.0, 0.0, 0.0));
    }

    #[test]
    fn friction_at_edge_uses_edge_friction() {
        let params = FrictionParams {
            edge_trace_fraction: 1.0,
            ..FrictionParams::default()
        };
        let result = friction(Vec3::new(100.0, 0.0, 0.0), &params);
        assert_vec(result, Vec3::new(20.0, 0.0, 0.0));
    }

    #[test]
    fn friction_ignores_tiny_speed_and_waterjump() {
        let velocity = Vec3::new(0.05, 0.0, 0.0);
        assert_vec(friction(velocity, &FrictionParams::default()), velocity);

        let params = FrictionParams {
            water_jump_time: 200.0,
            ..FrictionParams::default()
        };
        let velocity = Vec3::new(100.0, 0.0, 0.0);
        assert_vec(friction(velocity, &params), velocity);
    }

    #[test]
    fn gravity_uses_half_steps() {
        let params = GravityParams::default();
        let velocity = Vec3::new(0.0, 0.0, 0.0);

        let full = add_gravity(velocity, 0.0, &params);
        assert_vec(full.velocity, Vec3::new(0.0, 0.0, -80.0));

        let first = add_correct_gravity(velocity, 0.0, &params);
        assert_vec(first.velocity, Vec3::new(0.0, 0.0, -40.0));

        let fixed = fixup_gravity_velocity(first.velocity, &params);
        assert_vec(fixed, Vec3::new(0.0, 0.0, -80.0));
    }

    #[test]
    fn bunny_jump_cap_matches_original_fraction() {
        let velocity = Vec3::new(1000.0, 0.0, 0.0);
        let result = prevent_mega_bunny_jumping(velocity, 320.0);
        let expected = (1.7 * 320.0 / 1000.0) * 0.65 * 1000.0;
        assert!((result.length() - expected).abs() < EPS);
    }

    #[test]
    fn spline_fraction_endpoints_and_midpoint() {
        assert!((spline_fraction(0.0, 2.5) - 0.0).abs() < EPS);
        assert!((spline_fraction(0.4, 2.5) - 1.0).abs() < EPS);
        let mid = spline_fraction(0.2, 2.5);
        assert!((mid - 0.5).abs() < EPS);
    }

    #[test]
    fn calc_roll_follows_right_vector_sign() {
        let roll = calc_roll(Vec3::ZERO, Vec3::new(0.0, -100.0, 0.0), 2.0, 100.0);
        assert!((roll - 2.0).abs() < EPS);

        let roll = calc_roll(Vec3::ZERO, Vec3::new(0.0, 100.0, 0.0), 2.0, 100.0);
        assert!((roll + 2.0).abs() < EPS);
    }

    #[test]
    fn drop_punch_angle_decays_linearly() {
        let result = drop_punch_angle(Vec3::new(10.0, 0.0, 0.0), 0.1);
        assert_vec(result, Vec3::new(8.5, 0.0, 0.0));
    }

    /// Test world that always returns the same plane and fraction.
    struct PlaneWorld {
        normal: Vec3,
        fraction: f32,
        all_solid: bool,
        ent: i32,
    }

    impl PlaneWorld {
        fn empty() -> Self {
            Self {
                normal: Vec3::ZERO,
                fraction: 1.0,
                all_solid: false,
                ent: -1,
            }
        }

        fn plane(normal: Vec3, fraction: f32, ent: i32) -> Self {
            Self {
                normal,
                fraction,
                all_solid: false,
                ent,
            }
        }

        fn solid() -> Self {
            Self {
                normal: Vec3::ZERO,
                fraction: 0.0,
                all_solid: true,
                ent: -1,
            }
        }
    }

    impl TraceWorld for PlaneWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            if self.all_solid {
                return TraceResult {
                    all_solid: true,
                    start_solid: true,
                    fraction: 0.0,
                    end_pos: start,
                    ent: self.ent,
                    ..TraceResult::default()
                };
            }

            if self.fraction >= 1.0 {
                return TraceResult {
                    fraction: 1.0,
                    end_pos: end,
                    ent: self.ent,
                    ..TraceResult::default()
                };
            }

            TraceResult {
                fraction: self.fraction,
                end_pos: start + (end - start) * self.fraction,
                plane_normal: self.normal,
                ent: self.ent,
                ..TraceResult::default()
            }
        }
    }

    #[test]
    fn fly_move_in_empty_space_travels_full_distance() {
        let mut world = PlaneWorld::empty();
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(100.0, 20.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_vec(result.origin, Vec3::new(10.0, 2.0, 0.0));
        assert_vec(result.velocity, Vec3::new(100.0, 20.0, 0.0));
        assert_eq!(result.blocked, 0);
        assert!(touched.is_empty());
    }

    #[test]
    fn fly_move_stops_against_wall_and_registers_touch() {
        let mut world = PlaneWorld::plane(Vec3::new(1.0, 0.0, 0.0), 0.5, 1);
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(100.0, 0.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_vec(result.origin, Vec3::new(5.0, 0.0, 0.0));
        assert_vec(result.velocity, Vec3::ZERO);
        assert_eq!(result.blocked, 2);
        assert_eq!(touched.len(), 1);
        assert_eq!(touched[0].ent, 1);
        assert_vec(touched[0].delta_velocity, Vec3::new(100.0, 0.0, 0.0));
    }

    #[test]
    fn fly_move_reports_floor_block_and_slides() {
        let mut world = PlaneWorld::plane(Vec3::new(0.0, 0.0, 1.0), 0.5, 1);
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(10.0, 0.0, -10.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: false,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_eq!(result.blocked & 1, 1);
        assert!((result.velocity.z - 0.0).abs() < EPS);
        assert!((result.velocity.x - 10.0).abs() < EPS);
    }

    #[test]
    fn fly_move_trapped_in_solid_returns_four() {
        let mut world = PlaneWorld::solid();
        let mut touched = Vec::new();
        let start = Vec3::new(64.0, 32.0, 16.0);
        let mut state = FlyMoveState {
            origin: start,
            velocity: Vec3::new(100.0, 0.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_eq!(result.blocked, 4);
        assert_vec(result.origin, start);
        assert_vec(result.velocity, Vec3::ZERO);
        assert!(touched.is_empty());
    }

    #[test]
    fn add_to_touched_deduplicates_by_entity() {
        let mut touched = Vec::new();
        let trace = TraceResult {
            ent: 7,
            ..TraceResult::default()
        };

        assert!(add_to_touched(
            &mut touched,
            trace,
            Vec3::new(1.0, 0.0, 0.0)
        ));
        assert!(!add_to_touched(
            &mut touched,
            trace,
            Vec3::new(2.0, 0.0, 0.0)
        ));
        assert_eq!(touched.len(), 1);
        assert_vec(touched[0].delta_velocity, Vec3::new(1.0, 0.0, 0.0));
    }
}
