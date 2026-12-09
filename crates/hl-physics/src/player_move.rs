//! One complete player step, ported from `PM_PlayerMove` and its helpers.
//!
//! The order decides GoldSrc movement, so it must not be rearranged:
//!
//! 1. parameter checks (speed clamp, `IN_USE` slow-down, punch decay, angles);
//! 2. timers and `frametime`;
//! 3. `PM_CatagorizePosition` (water and ground);
//! 4. ladder detection;
//! 5. `PM_Duck`;
//! 6. `PM_LadderMove`, or the movement-type dispatch
//!    (`NONE`, `NOCLIP`, `FLY`, `WALK`);
//! 7. inside `WALK`: gravity, water, jump, friction, walk or air move,
//!    re-categorize, gravity fixup and the final `FL_ONGROUND`.
//!
//! Implemented helpers: `PM_CheckParamters`, `PM_ReduceTimers`,
//! `PM_DropPunchAngle`, `PM_CalcRoll`, `PM_AirMove`, `PM_Friction`,
//! `PM_NoClip`, `PM_Jump`, `PM_CheckWaterJump` and `PM_WaterJump`.
//!
//! Not implemented, and documented so it is not mistaken for parity:
//! `PM_CheckStuck` and the 54-offset stuck table (a player inside a solid is
//! only reported), studio hitboxes, `SOLID_CUSTOM` sweeps, and every sound or
//! particle call. `PM_CheckFalling` records `flFallVelocity`; the landing sound
//! and punch belong to the engine and game layers.
//!
//! Reference: `pm_shared.c` in hlsdk-portable.

use hl_math::{Vec3, angle_vectors};

use crate::duck::{duck, reduce_timers};
use crate::ladder::{LadderMoveParams, LadderWorld, ladder_move};
use crate::position::categorize_position;
use crate::state::{
    FL_DUCKING, FL_FROZEN, FL_ONGROUND, FL_ONTRAIN, FL_WATERJUMP, IN_JUMP, IN_USE, MOVETYPE_FLY,
    MOVETYPE_NOCLIP, MOVETYPE_NONE, MOVETYPE_TOSS, MOVETYPE_WALK, MoveWorld, PlayerState, Usercmd,
};
use crate::walk::{WalkMoveParams, WalkMoveState, walk_move};
use crate::water::{CheckWaterParams, WaterMoveParams, WaterMoveState, check_water, water_move};
use crate::{
    AccelerateParams, FlyMoveState, FrictionParams, GravityParams, MoveVars, PM_NORMAL,
    TraceResult, add_correct_gravity, add_to_touched, air_accelerate, calc_roll, check_velocity,
    drop_punch_angle, fixup_gravity_velocity, fly_move, friction, prevent_mega_bunny_jumping,
};

/// `WJ_HEIGHT`: water jump probe height.
pub const WJ_HEIGHT: f32 = 8.0;
/// `PM_DEAD_VIEWHEIGHT`.
pub const PM_DEAD_VIEWHEIGHT: f32 = -8.0;

/// Server and movement settings for one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveParams {
    pub move_vars: MoveVars,
    /// `pmove->maxspeed` from the server.
    pub max_speed: f32,
    /// `pmove->clientmaxspeed` (zero means "no per-player limit").
    pub client_max_speed: f32,
    /// Multiplayer disables the friction reset at the end of the step.
    pub multiplayer: bool,
}

impl Default for MoveParams {
    fn default() -> Self {
        Self {
            move_vars: MoveVars::default(),
            max_speed: 320.0,
            client_max_speed: 0.0,
            multiplayer: false,
        }
    }
}

/// What changed during the step, for the caller and for traces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveReport {
    pub on_ground: bool,
    pub water_level: i32,
    pub water_type: i32,
    pub ducking: bool,
    pub move_type: i32,
    pub on_ladder: bool,
    /// The player was inside a solid at the start of the step.
    /// `PM_CheckStuck` is not ported, so nothing was done about it.
    pub started_stuck: bool,
}

/// Runs one player step (`PM_PlayerMove`).
pub fn player_move(
    params: &MoveParams,
    cmd: &mut Usercmd,
    state: &mut PlayerState,
    world: &mut impl LadderWorld,
) -> MoveReport {
    let move_vars = &params.move_vars;
    // Keep `pmove->usehull` and the trace source in step, whatever the caller left.
    world.set_use_hull(state.use_hull);

    // `PM_CheckParamters`: speed limit, `IN_USE` slow-down, command clamping.
    let mut max_speed = params.max_speed;
    if params.client_max_speed != 0.0 {
        max_speed = max_speed.min(params.client_max_speed);
    }
    let spd = (cmd.forward_move * cmd.forward_move
        + cmd.side_move * cmd.side_move
        + cmd.up_move * cmd.up_move)
        .sqrt();
    if state.is_on_ground() && cmd.buttons & IN_USE != 0 {
        max_speed *= 1.0 / 3.0;
    }
    if spd != 0.0 && spd > max_speed {
        let ratio = max_speed / spd;
        cmd.forward_move *= ratio;
        cmd.side_move *= ratio;
        cmd.up_move *= ratio;
    }
    if state.flags & FL_FROZEN != 0 || state.flags & FL_ONTRAIN != 0 || state.dead {
        cmd.forward_move = 0.0;
        cmd.side_move = 0.0;
        cmd.up_move = 0.0;
    }

    state.punch_angle = drop_punch_angle(state.punch_angle, cmd.msec as f32 * 0.001);

    if !state.dead {
        let mut view = cmd.view_angles;
        view += state.punch_angle;
        state.angles.z = calc_roll(
            view,
            state.velocity,
            move_vars.roll_angle,
            move_vars.roll_speed,
        ) * 4.0;
        state.angles.x = view.x;
        state.angles.y = view.y;
        if state.angles.y > 180.0 {
            state.angles.y -= 360.0;
        }
    }

    if state.dead {
        state.view_offset.z = PM_DEAD_VIEWHEIGHT;
    }

    state.time += cmd.msec as f32 * 0.001;
    reduce_timers(state, cmd.msec);

    let frametime = cmd.msec as f32 * 0.001;

    state.touched.clear();

    // `PM_CheckStuck` is not ported; the condition is only reported.
    let started_stuck = world.stuck_at(state.origin);
    if started_stuck && state.movetype != MOVETYPE_NOCLIP && state.movetype != MOVETYPE_NONE {
        // The original lets the player try to duck out of a solid.
        duck(cmd, state, &mut *world);
    }

    categorize_position(state, &mut *world);
    state.old_water_level = state.water_level;

    if state.on_ground == -1 {
        state.fall_velocity = -state.velocity.z;
    }

    // Ladder detection, skipped while dead or controlling a train.
    let ladder = if !state.dead && state.flags & FL_ONTRAIN == 0 {
        world.find_ladder(state.origin)
    } else {
        None
    };

    duck(cmd, state, &mut *world);

    let on_ladder = if !state.dead && state.flags & FL_ONTRAIN == 0 {
        match ladder {
            Some(ladder) => {
                ladder_move(
                    &LadderMoveParams {
                        max_speed,
                        buttons: cmd.buttons,
                    },
                    ladder,
                    state,
                    &mut *world,
                );
                true
            }
            None => {
                if state.movetype != MOVETYPE_WALK && state.movetype != MOVETYPE_NOCLIP {
                    state.movetype = MOVETYPE_WALK;
                }
                false
            }
        }
    } else {
        false
    };

    match state.movetype {
        MOVETYPE_NONE => {}
        MOVETYPE_NOCLIP => noclip_move(cmd, state, frametime),
        MOVETYPE_TOSS => {
            // `PM_Physics_Toss` serves non-player entities; a walking player
            // does not enter this case.
        }
        MOVETYPE_FLY => {
            let water = check_water(
                &CheckWaterParams {
                    origin: state.origin,
                    player_mins: state.player_mins(),
                    player_maxs: state.player_maxs(),
                    view_offset: state.view_offset,
                },
                state.base_velocity,
                &mut *world,
            );
            state.water_level = water.water_level;
            state.water_type = water.water_type;
            state.base_velocity = water.base_velocity;

            if cmd.buttons & IN_JUMP != 0 {
                if !on_ladder {
                    jump(cmd, state, max_speed);
                }
            } else {
                state.old_buttons &= !IN_JUMP;
            }

            let on_ground = state.is_on_ground();
            let player_friction = state.friction;
            let mut fly = FlyMoveState {
                origin: state.origin,
                velocity: state.velocity + state.base_velocity,
                frametime,
                movetype: state.movetype,
                on_ground,
                player_friction,
                bounce: move_vars.bounce,
                touched: &mut state.touched,
            };
            let result = fly_move(&mut fly, &mut *world);
            state.origin = result.origin;
            state.velocity = result.velocity - state.base_velocity;
        }
        _ => walk_case(
            params,
            cmd,
            state,
            &mut *world,
            frametime,
            max_speed,
            on_ladder,
        ),
    }

    if state.on_ground != -1 {
        state.flags |= FL_ONGROUND;
    } else {
        state.flags &= !FL_ONGROUND;
    }

    // Reset the friction modifier so friction triggers keep working.
    if state.movetype == MOVETYPE_WALK && !params.multiplayer {
        state.friction = 1.0;
    }

    MoveReport {
        on_ground: state.is_on_ground(),
        water_level: state.water_level,
        water_type: state.water_type,
        ducking: state.flags & FL_DUCKING != 0,
        move_type: state.movetype,
        on_ladder,
        started_stuck,
    }
}

fn walk_case(
    params: &MoveParams,
    cmd: &mut Usercmd,
    state: &mut PlayerState,
    world: &mut impl MoveWorld,
    frametime: f32,
    max_speed: f32,
    on_ladder: bool,
) {
    let move_vars = &params.move_vars;
    let gravity = GravityParams {
        gravity: move_vars.gravity,
        ent_gravity: if state.gravity != 0.0 {
            state.gravity
        } else {
            1.0
        },
        frametime,
        max_velocity: move_vars.max_velocity,
    };

    if !state.in_water() {
        let result = add_correct_gravity(state.velocity, state.base_velocity.z, &gravity);
        state.velocity = result.velocity;
        state.base_velocity.z = 0.0;
    }

    // Leaping out of the water: only the counters are updated.
    if state.water_jump_time != 0.0 {
        water_jump(cmd, state);
        slide(state, &mut *world, frametime, move_vars.bounce);
        let water = check_water(
            &CheckWaterParams {
                origin: state.origin,
                player_mins: state.player_mins(),
                player_maxs: state.player_maxs(),
                view_offset: state.view_offset,
            },
            state.base_velocity,
            &mut *world,
        );
        state.water_level = water.water_level;
        state.water_type = water.water_type;
        state.base_velocity = water.base_velocity;
        return;
    }

    if state.water_level >= 2 {
        if state.water_level == 2 {
            check_water_jump(state, &mut *world);
        }

        if state.velocity.z < 0.0 && state.water_jump_time != 0.0 {
            state.water_jump_time = 0.0;
        }

        if cmd.buttons & IN_JUMP != 0 {
            jump(cmd, state, max_speed);
        } else {
            state.old_buttons &= !IN_JUMP;
        }

        let basis = angle_vectors(state.angles);
        let on_ground = state.is_on_ground();
        let player_friction = state.friction;
        let water_params = WaterMoveParams {
            forward: basis.forward,
            right: basis.right,
            forward_move: cmd.forward_move,
            side_move: cmd.side_move,
            up_move: cmd.up_move,
            max_speed,
            accelerate: move_vars.water_accelerate,
            friction: move_vars.friction,
            player_friction,
            frametime,
            step_size: move_vars.step_size,
            bounce: move_vars.bounce,
            on_ground,
        };
        let mut water_state = WaterMoveState {
            origin: state.origin,
            velocity: state.velocity,
            base_velocity: state.base_velocity,
            touched: &mut state.touched,
        };
        let result = water_move(&water_params, &mut water_state, &mut *world);
        state.origin = result.origin;
        state.velocity = result.velocity - state.base_velocity;

        categorize_position(state, &mut *world);
        return;
    }

    // Not underwater: jump, friction, walk or air move.
    if cmd.buttons & IN_JUMP != 0 {
        if !on_ladder {
            jump(cmd, state, max_speed);
        }
    } else {
        state.old_buttons &= !IN_JUMP;
    }

    if state.is_on_ground() {
        state.velocity.z = 0.0;
        friction_step(state, &mut *world, frametime, move_vars);
    }

    check_velocity(
        &mut state.velocity,
        &mut state.origin,
        move_vars.max_velocity,
    );

    let basis = angle_vectors(state.angles);

    if state.is_on_ground() {
        let walk_params = WalkMoveParams {
            forward: basis.forward,
            right: basis.right,
            forward_move: cmd.forward_move,
            side_move: cmd.side_move,
            max_speed,
            accelerate: move_vars.accelerate,
            frametime,
            step_size: move_vars.step_size,
            bounce: move_vars.bounce,
            player_friction: state.friction,
            on_ground: true,
            water_level: state.water_level,
            water_jump_time: state.water_jump_time,
            dead: state.dead,
        };
        let mut walk_state = WalkMoveState {
            origin: state.origin,
            velocity: state.velocity,
            base_velocity: state.base_velocity,
            up: Vec3::ZERO,
            touched: &mut state.touched,
        };
        let result = walk_move(&walk_params, &mut walk_state, &mut *world);
        state.origin = result.origin;
        state.velocity = result.velocity;
    } else {
        air_move(
            &basis.forward,
            &basis.right,
            cmd,
            state,
            &mut *world,
            frametime,
            max_speed,
            move_vars,
        );
    }

    categorize_position(state, &mut *world);
    state.velocity -= state.base_velocity;
    check_velocity(
        &mut state.velocity,
        &mut state.origin,
        move_vars.max_velocity,
    );

    if !state.in_water() {
        state.velocity = fixup_gravity_velocity(state.velocity, &gravity);
    }

    if state.is_on_ground() {
        state.velocity.z = 0.0;
    }
}

/// `PM_AirMove`.
///
/// Eight parameters follow the C function and its call site (`pmove`, `cmd`,
/// `movevars`, `frametime`, `forward`, `right`, `maxspeed`, `pmove->flags`).
#[allow(clippy::too_many_arguments)]
fn air_move(
    forward: &Vec3,
    right: &Vec3,
    cmd: &Usercmd,
    state: &mut PlayerState,
    world: &mut impl MoveWorld,
    frametime: f32,
    max_speed: f32,
    move_vars: &MoveVars,
) {
    let mut forward = *forward;
    let mut right = *right;
    forward.z = 0.0;
    right.z = 0.0;
    let (forward, _) = forward.normalize();
    let (right, _) = right.normalize();

    let mut wish_vel = Vec3::new(
        forward.x * cmd.forward_move + right.x * cmd.side_move,
        forward.y * cmd.forward_move + right.y * cmd.side_move,
        0.0,
    );
    let (wish_dir, wish_speed) = wish_vel.normalize();
    // The original also scales `wishvel` here, but never reads it again.
    if wish_speed > max_speed {
        wish_vel = wish_vel * (max_speed / wish_speed);
    }
    let _scaled = wish_vel;
    let wish_speed = wish_speed.min(max_speed);

    state.velocity = air_accelerate(
        state.velocity,
        wish_dir,
        wish_speed,
        AccelerateParams {
            accel: move_vars.air_accelerate,
            frametime,
            friction: state.friction,
            dead: state.dead,
            water_jump_time: state.water_jump_time,
        },
    );

    let on_ground = state.is_on_ground();
    let player_friction = state.friction;
    let mut fly = FlyMoveState {
        origin: state.origin,
        velocity: state.velocity + state.base_velocity,
        frametime,
        movetype: state.movetype,
        on_ground,
        player_friction,
        bounce: move_vars.bounce,
        touched: &mut state.touched,
    };
    let result = fly_move(&mut fly, world);
    state.origin = result.origin;
    state.velocity = result.velocity;
}

/// `PM_Friction`, including the edge probe.
fn friction_step(
    state: &mut PlayerState,
    world: &mut impl MoveWorld,
    frametime: f32,
    move_vars: &MoveVars,
) {
    if state.water_jump_time != 0.0 {
        return;
    }

    let speed = state.velocity.length();
    if speed < 0.1 {
        return;
    }

    let mut edge_fraction = 0.0;
    if state.is_on_ground() {
        let start = Vec3::new(
            state.origin.x + state.velocity.x / speed * 16.0,
            state.origin.y + state.velocity.y / speed * 16.0,
            state.origin.z + state.player_mins().z,
        );
        let stop = Vec3::new(start.x, start.y, start.z - 34.0);
        let trace = world.player_trace(start, stop, PM_NORMAL, -1);
        edge_fraction = trace.fraction;
    }

    state.velocity = friction(
        state.velocity,
        &FrictionParams {
            on_ground: state.is_on_ground(),
            frametime,
            move_friction: move_vars.friction,
            edge_friction: move_vars.edge_friction,
            stop_speed: move_vars.stop_speed,
            player_friction: state.friction,
            edge_trace_fraction: edge_fraction,
            water_jump_time: state.water_jump_time,
        },
    );
}

/// `PM_NoClip`.
fn noclip_move(cmd: &Usercmd, state: &mut PlayerState, frametime: f32) {
    let basis = angle_vectors(state.angles);
    let (forward, _) = basis.forward.normalize();
    let (right, _) = basis.right.normalize();

    let mut wish_vel = forward * cmd.forward_move + right * cmd.side_move;
    wish_vel.z += cmd.up_move;

    state.origin += wish_vel * frametime;
    state.velocity = Vec3::ZERO;
}

/// `PM_Jump`.
///
/// The `tfc`, super-long-jump and bunny-jump physinfo keys are not applicable
/// here: single-player Half-Life has no super long jump and does not enable
/// `bj`. The weapon and step sounds of the original are engine calls.
pub fn jump(cmd: &mut Usercmd, state: &mut PlayerState, max_speed: f32) {
    if state.dead {
        state.old_buttons |= IN_JUMP;
        return;
    }

    if state.water_jump_time != 0.0 {
        state.water_jump_time -= cmd.msec as f32;
        if state.water_jump_time < 0.0 {
            state.water_jump_time = 0.0;
        }
        return;
    }

    if state.water_level >= 2 {
        // Swimming, not jumping.
        state.on_ground = -1;
        state.velocity.z = match state.water_type {
            crate::hull::CONTENTS_WATER => 100.0,
            crate::hull::CONTENTS_SLIME => 80.0,
            _ => 50.0,
        };
        return;
    }

    if state.on_ground == -1 {
        state.old_buttons |= IN_JUMP;
        return;
    }

    if state.old_buttons & IN_JUMP != 0 {
        // No pogo stick.
        return;
    }

    state.on_ground = -1;

    state.velocity = prevent_mega_bunny_jumping(state.velocity, max_speed);

    // Jump height is 45 units; the original writes `sqrt(2 * 800 * 45)`
    // because gravity is fixed at 800 there.
    state.velocity.z = (2.0 * 800.0 * 45.0_f32).sqrt();

    let gravity = GravityParams {
        gravity: 800.0,
        ent_gravity: 1.0,
        frametime: cmd.msec as f32 * 0.001,
        max_velocity: 2000.0,
    };
    state.velocity = fixup_gravity_velocity(state.velocity, &gravity);

    state.old_buttons |= IN_JUMP;
}

/// `PM_CheckWaterJump`: start a jump out of water against a wall.
pub fn check_water_jump(state: &mut PlayerState, world: &mut impl MoveWorld) {
    if state.water_jump_time != 0.0 {
        return;
    }
    if state.velocity.z < -180.0 {
        return;
    }

    let (flat_velocity, current_speed) =
        Vec3::new(state.velocity.x, state.velocity.y, 0.0).normalize();

    let forward = angle_vectors(state.angles).forward;
    let (flat_forward, _) = Vec3::new(forward.x, forward.y, 0.0).normalize();

    if current_speed != 0.0 && flat_velocity.dot(flat_forward) < 0.0 {
        return;
    }

    let mut start = Vec3::new(state.origin.x, state.origin.y, state.origin.z + WJ_HEIGHT);
    let mut end = start + flat_forward * 24.0;

    let save_hull = state.use_hull;
    state.use_hull = 2;
    world.set_use_hull(2);

    let trace = world.player_trace(start, end, PM_NORMAL, -1);
    if trace.fraction < 1.0 && trace.plane_normal.z.abs() < 0.1 {
        // Facing a near vertical wall.
        start.z += state.player_maxs().z - WJ_HEIGHT;
        end = start + flat_forward * 24.0;
        state.move_dir = trace.plane_normal * -50.0;

        let trace = world.player_trace(start, end, PM_NORMAL, -1);
        if trace.fraction == 1.0 {
            state.water_jump_time = 2000.0;
            state.velocity.z = 225.0;
            state.old_buttons |= IN_JUMP;
            state.flags |= FL_WATERJUMP;
        }
    }

    state.use_hull = save_hull;
    world.set_use_hull(save_hull);
}

/// `PM_WaterJump`.
pub fn water_jump(cmd: &mut Usercmd, state: &mut PlayerState) {
    if state.water_jump_time > 10_000.0 {
        state.water_jump_time = 10_000.0;
    }
    if state.water_jump_time == 0.0 {
        return;
    }

    state.water_jump_time -= cmd.msec as f32;
    if state.water_jump_time < 0.0 || state.water_level == 0 {
        state.water_jump_time = 0.0;
        state.flags &= !FL_WATERJUMP;
    }

    state.velocity.x = state.move_dir.x;
    state.velocity.y = state.move_dir.y;
}

/// One `PM_FlyMove`, used by the water-jump path.
fn slide(state: &mut PlayerState, world: &mut impl MoveWorld, frametime: f32, bounce: f32) {
    let on_ground = state.is_on_ground();
    let player_friction = state.friction;
    let mut fly = FlyMoveState {
        origin: state.origin,
        velocity: state.velocity,
        frametime,
        movetype: state.movetype,
        on_ground,
        player_friction,
        bounce,
        touched: &mut state.touched,
    };
    let result = fly_move(&mut fly, world);
    state.origin = result.origin;
    state.velocity = result.velocity;
}

/// Records a touch with the given impact velocity (`PM_AddToTouched`).
pub fn touch(state: &mut PlayerState, trace: TraceResult, velocity: Vec3) -> bool {
    add_to_touched(&mut state.touched, trace, velocity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TraceWorld;
    use crate::collision::{CollisionWorld, PhysEntity};
    use crate::hull::CONTENTS_EMPTY;

    /// Flat floor at z = 0, no water.
    struct FlatWorld;

    impl MoveWorld for FlatWorld {}

    impl TraceWorld for FlatWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            if start == end {
                return TraceResult {
                    fraction: 1.0,
                    end_pos: end,
                    ..TraceResult::default()
                };
            }
            if end.z < 0.0 && start.z >= 0.0 {
                let fraction = (start.z / (start.z - end.z)).clamp(0.0, 1.0);
                return TraceResult {
                    fraction,
                    end_pos: start + (end - start) * fraction,
                    plane_normal: Vec3::new(0.0, 0.0, 1.0),
                    ent: 0,
                    ..TraceResult::default()
                };
            }
            TraceResult {
                fraction: 1.0,
                end_pos: end,
                ..TraceResult::default()
            }
        }

        fn point_contents(&mut self, _point: Vec3) -> (i32, i32) {
            (CONTENTS_EMPTY, CONTENTS_EMPTY)
        }
    }

    impl crate::ladder::LadderWorld for FlatWorld {
        fn find_ladder(&mut self, _origin: Vec3) -> Option<usize> {
            None
        }

        fn model_bounds(&self, _entity: usize) -> Option<(Vec3, Vec3)> {
            None
        }

        fn trace_model(&self, _entity: usize, _start: Vec3, end: Vec3) -> TraceResult {
            TraceResult {
                end_pos: end,
                ..TraceResult::default()
            }
        }
    }

    fn walking_state() -> PlayerState {
        PlayerState {
            origin: Vec3::ZERO,
            on_ground: 0,
            ..PlayerState::default()
        }
    }

    #[test]
    fn walking_forward_accelerates_and_moves() {
        let mut state = walking_state();
        let mut cmd = Usercmd {
            forward_move: 320.0,
            msec: 100,
            ..Usercmd::default()
        };
        let params = MoveParams::default();

        player_move(&params, &mut cmd, &mut state, &mut FlatWorld);

        assert!(state.velocity.x > 0.0);
        assert!(state.origin.x > 0.0);
        assert_eq!(state.flags & FL_ONGROUND, FL_ONGROUND);
    }

    #[test]
    fn standing_still_keeps_the_player_in_place() {
        let mut state = walking_state();
        let mut cmd = Usercmd::default();
        let params = MoveParams::default();

        player_move(&params, &mut cmd, &mut state, &mut FlatWorld);

        assert_eq!(state.velocity, Vec3::ZERO);
        assert!(state.origin.length() < 1.0e-6);
    }

    #[test]
    fn jumping_leaves_the_ground_with_the_original_impulse() {
        let mut state = walking_state();
        let mut cmd = Usercmd {
            buttons: IN_JUMP,
            msec: 100,
            ..Usercmd::default()
        };
        let params = MoveParams::default();

        player_move(&params, &mut cmd, &mut state, &mut FlatWorld);

        // `PM_Jump` applies its own half of gravity, and the end of the move
        // applies the other half: at 100 ms the impulse 268.3 loses 80 in
        // total, exactly as the original does. A single-frame jump therefore
        // leaves ~188 units/s upward.
        assert!(
            (state.velocity.z - 188.328_16).abs() < 0.01,
            "velocity {:?}",
            state.velocity
        );
        assert!(!state.is_on_ground() && state.origin.z > 0.0);
        assert_ne!(state.old_buttons & IN_JUMP, 0);
    }

    #[test]
    fn ducking_changes_the_hull_and_scales_speed() {
        let mut state = walking_state();
        state.in_duck = true;
        state.old_buttons = crate::state::IN_DUCK;
        state.duck_time = 500.0;
        let mut cmd = Usercmd {
            buttons: crate::state::IN_DUCK,
            forward_move: 320.0,
            msec: 100,
            ..Usercmd::default()
        };
        let params = MoveParams::default();

        player_move(&params, &mut cmd, &mut state, &mut FlatWorld);

        assert_eq!(state.use_hull, 1);
        assert_ne!(state.flags & FL_DUCKING, 0);
        assert!((state.view_offset.z - 12.0).abs() < 1.0e-4);
    }

    /// A real BSP: the player must land on the map floor and stay there.
    #[test]
    fn real_map_step_keeps_the_player_on_the_floor() {
        let Some(assets) = std::env::var("HL_ASSETS_DIR")
            .ok()
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_dir())
        else {
            eprintln!("assets not found: real map step test skipped");
            return;
        };

        let data = std::fs::read(assets.join("valve/maps/c1a0.bsp")).expect("read c1a0.bsp");
        let bsp = hl_formats::bsp::Bsp::parse(data).expect("parse c1a0.bsp");
        let entities = bsp.entities();
        let Some(spawn) = spawn_origin(&entities) else {
            eprintln!("c1a0 has no info_player_start: step test skipped");
            return;
        };

        let mut world = CollisionWorld::from_bsp(&bsp).expect("world");
        let mut state = PlayerState {
            origin: spawn + Vec3::new(0.0, 0.0, 1.0),
            ..PlayerState::default()
        };
        let mut cmd = Usercmd {
            msec: 100,
            ..Usercmd::default()
        };
        let params = MoveParams::default();

        // Let the player fall and land.
        for _ in 0..60 {
            player_move(&params, &mut cmd, &mut state, &mut world);
        }
        assert!(state.is_on_ground(), "the player did not land: {state:?}");

        let resting = state.origin;
        for _ in 0..20 {
            player_move(&params, &mut cmd, &mut state, &mut world);
        }
        assert!(
            (state.origin - resting).length() < 1.0,
            "the player drifted while standing still: {resting:?} -> {:?}",
            state.origin
        );
    }

    fn spawn_origin(entities: &str) -> Option<Vec3> {
        for block in entities.split('{').skip(1) {
            let block = block.split('}').next().unwrap_or("");
            let values: Vec<&str> = block.split('"').skip(1).step_by(2).map(str::trim).collect();
            let mut is_spawn = false;
            let mut origin = None;
            for pair in values.chunks_exact(2) {
                if pair[0] == "classname" {
                    is_spawn = pair[1] == "info_player_start";
                } else if pair[0] == "origin" {
                    let mut parts = pair[1].split_whitespace();
                    origin = Some(Vec3::new(
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                    ));
                }
            }
            if is_spawn {
                return origin;
            }
        }
        None
    }

    #[test]
    fn a_box_entity_stops_a_walking_player() {
        let mut world = CollisionWorld::empty();

        // A floor whose top is at z = 0, so the player keeps `onground`.
        world.add_entity(PhysEntity::bbox(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(-512.0, -512.0, -100.0),
            Vec3::new(512.0, 512.0, -36.0),
        ));

        world.add_entity(PhysEntity::bbox(
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(-16.0, -64.0, 0.0),
            Vec3::new(16.0, 64.0, 72.0),
        ));

        let mut state = walking_state();
        let mut cmd = Usercmd {
            forward_move: 320.0,
            msec: 100,
            ..Usercmd::default()
        };
        let params = MoveParams::default();

        for _ in 0..60 {
            player_move(&params, &mut cmd, &mut state, &mut world);
        }

        assert!(
            state.origin.x < 100.0,
            "the player went through the box: {:?}",
            state.origin
        );
    }
}
