//! Ground movement for `MOVETYPE_WALK`, ported from `PM_WalkMove`.
//!
//! The function tries the direct move first, then compares a plain slide with a
//! slide that steps up one stair height. It keeps the attempt that travels
//! farther on the horizontal plane. Ladders, water movement and ducking are not
//! part of this unit and stay in `PM_` callers for now.
//!
//! Reference: `pm_shared.c` in hlsdk-portable. The order of the operations, the
//! `1.0` speed cut-off and the `0.7` floor test are unchanged.

use hl_math::Vec3;

use crate::{
    AccelerateParams, FlyMoveState, MOVETYPE_WALK, PM_NORMAL, TraceResult, TraceWorld, accelerate,
    fly_move,
};

/// Inputs of one ground move step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkMoveParams {
    /// View forward vector; the Z part is removed and the rest normalised.
    pub forward: Vec3,
    /// View right vector; the Z part is removed and the rest normalised.
    pub right: Vec3,
    /// `usercmd.forwardmove`.
    pub forward_move: f32,
    /// `usercmd.sidemove`.
    pub side_move: f32,
    /// Server maximum speed (`pmove->maxspeed`).
    pub max_speed: f32,
    /// Ground acceleration (`movevars.accelerate`).
    pub accelerate: f32,
    pub frametime: f32,
    /// Stair height (`movevars.stepsize`).
    pub step_size: f32,
    /// Bounce factor (`movevars.bounce`).
    pub bounce: f32,
    /// Player friction multiplier (`pmove->friction`).
    pub player_friction: f32,
    /// `true` when `onground != -1`.
    pub on_ground: bool,
    pub water_level: i32,
    /// Non-zero while jumping out of water.
    pub water_jump_time: f32,
    pub dead: bool,
}

impl Default for WalkMoveParams {
    fn default() -> Self {
        Self {
            forward: Vec3::new(1.0, 0.0, 0.0),
            right: Vec3::new(0.0, 1.0, 0.0),
            forward_move: 0.0,
            side_move: 0.0,
            max_speed: 320.0,
            accelerate: 10.0,
            frametime: 0.1,
            step_size: 18.0,
            bounce: 1.0,
            player_friction: 1.0,
            on_ground: true,
            water_level: 0,
            water_jump_time: 0.0,
            dead: false,
        }
    }
}

/// Mutable player state used by [`walk_move`].
pub struct WalkMoveState<'a> {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub base_velocity: Vec3,
    /// `pmove->up`: origin of the successful step-up attempt.
    pub up: Vec3,
    /// Touch list, shared by both slide attempts and de-duplicated by entity.
    pub touched: &'a mut Vec<TraceResult>,
}

/// Result of [`walk_move`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkMoveResult {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub up: Vec3,
}

/// Moves a walking player for one frame (`PM_WalkMove`).
pub fn walk_move(
    params: &WalkMoveParams,
    state: &mut WalkMoveState<'_>,
    world: &mut impl TraceWorld,
) -> WalkMoveResult {
    // Zero the Z part of the movement vectors and normalise the remainder.
    let mut forward = params.forward;
    forward.z = 0.0;
    let (forward, _) = forward.normalize();

    let mut right = params.right;
    right.z = 0.0;
    let (right, _) = right.normalize();

    let wish_vel = Vec3::new(
        forward.x * params.forward_move + right.x * params.side_move,
        forward.y * params.forward_move + right.y * params.side_move,
        0.0,
    );

    let (wish_dir, mut wish_speed) = wish_vel.normalize();
    // The original also scales `wishvel` here. That scaled vector is never
    // read again: acceleration uses `wishdir` and `wishspeed`.
    if wish_speed > params.max_speed {
        wish_speed = params.max_speed;
    }

    // Ground acceleration does not use the vertical velocity.
    let mut velocity = state.velocity;
    velocity.z = 0.0;
    velocity = accelerate(
        velocity,
        wish_dir,
        wish_speed,
        AccelerateParams {
            accel: params.accelerate,
            frametime: params.frametime,
            friction: params.player_friction,
            dead: params.dead,
            water_jump_time: params.water_jump_time,
        },
    );
    velocity.z = 0.0;

    // Add base velocity (moving platforms, conveyors).
    velocity += state.base_velocity;

    if velocity.length() < 1.0 {
        state.velocity = Vec3::ZERO;
        return WalkMoveResult {
            origin: state.origin,
            velocity: Vec3::ZERO,
            up: state.up,
        };
    }

    // First try the direct move.
    let dest = Vec3::new(
        state.origin.x + velocity.x * params.frametime,
        state.origin.y + velocity.y * params.frametime,
        state.origin.z,
    );
    let trace = world.player_trace(state.origin, dest, PM_NORMAL, -1);
    if trace.fraction == 1.0 {
        state.origin = trace.end_pos;
        state.velocity = velocity;
        return WalkMoveResult {
            origin: state.origin,
            velocity,
            up: state.up,
        };
    }

    // Do not step up when airborne, unless in water.
    if !params.on_ground && params.water_level == 0 {
        state.velocity = velocity;
        return WalkMoveResult {
            origin: state.origin,
            velocity,
            up: state.up,
        };
    }

    if params.water_jump_time != 0.0 {
        state.velocity = velocity;
        return WalkMoveResult {
            origin: state.origin,
            velocity,
            up: state.up,
        };
    }

    // Slide forward on the ground.
    let original = state.origin;
    let original_velocity = velocity;
    slide(
        &mut state.origin,
        &mut velocity,
        params,
        world,
        state.touched,
    );
    let down = state.origin;
    let down_velocity = velocity;

    // Reset and try the step-up path.
    state.origin = original;
    velocity = original_velocity;

    let mut dest = state.origin;
    dest.z += params.step_size;
    let trace = world.player_trace(state.origin, dest, PM_NORMAL, -1);
    if !trace.start_solid && !trace.all_solid {
        state.origin = trace.end_pos;
    }

    slide(
        &mut state.origin,
        &mut velocity,
        params,
        world,
        state.touched,
    );

    // Then press down one step height.
    let mut dest = state.origin;
    dest.z -= params.step_size;
    let trace = world.player_trace(state.origin, dest, PM_NORMAL, -1);

    if trace.plane_normal.z < 0.7 {
        // Not on the ground any more: use the plain slide.
        state.origin = down;
        state.velocity = down_velocity;
        return WalkMoveResult {
            origin: state.origin,
            velocity: down_velocity,
            up: state.up,
        };
    }

    if !trace.start_solid && !trace.all_solid {
        state.origin = trace.end_pos;
    }
    let up = state.origin;

    // Keep the attempt that travelled farther on the horizontal plane.
    let down_dist = (down.x - original.x) * (down.x - original.x)
        + (down.y - original.y) * (down.y - original.y);
    let up_dist =
        (up.x - original.x) * (up.x - original.x) + (up.y - original.y) * (up.y - original.y);

    state.up = up;
    if down_dist > up_dist {
        state.origin = down;
        state.velocity = down_velocity;
        WalkMoveResult {
            origin: down,
            velocity: down_velocity,
            up,
        }
    } else {
        // Keep the X and Y of the step-up attempt, but the fall speed of the
        // plain slide.
        velocity.z = down_velocity.z;
        state.velocity = velocity;
        WalkMoveResult {
            origin: state.origin,
            velocity,
            up,
        }
    }
}

/// Runs `PM_FlyMove` once on the current origin and velocity.
fn slide(
    origin: &mut Vec3,
    velocity: &mut Vec3,
    params: &WalkMoveParams,
    world: &mut impl TraceWorld,
    touched: &mut Vec<TraceResult>,
) {
    let mut state = FlyMoveState {
        origin: *origin,
        velocity: *velocity,
        frametime: params.frametime,
        movetype: MOVETYPE_WALK,
        on_ground: params.on_ground,
        player_friction: params.player_friction,
        bounce: params.bounce,
        touched,
    };
    let result = fly_move(&mut state, world);
    *origin = result.origin;
    *velocity = result.velocity;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TraceResult;

    const EPS: f32 = 1.0e-4;

    fn assert_vec(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < EPS,
            "actual={actual:?} expected={expected:?}"
        );
    }

    /// Empty world: every trace reaches its end.
    struct EmptyWorld;

    impl TraceWorld for EmptyWorld {
        fn player_trace(
            &mut self,
            _start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            TraceResult {
                fraction: 1.0,
                end_pos: end,
                ..TraceResult::default()
            }
        }
    }

    /// Wall at x = 10 for z below 16, with a free floor at z = 16.
    struct StepWorld;

    impl TraceWorld for StepWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            if start.z == end.z {
                if start.z < 16.0 && end.x > 10.0 {
                    let fraction = ((10.0 - start.x) / (end.x - start.x)).clamp(0.0, 1.0);
                    return TraceResult {
                        fraction,
                        end_pos: start + (end - start) * fraction,
                        plane_normal: Vec3::new(-1.0, 0.0, 0.0),
                        ..TraceResult::default()
                    };
                }
                return TraceResult {
                    fraction: 1.0,
                    end_pos: end,
                    ..TraceResult::default()
                };
            }

            if end.z > start.z {
                return TraceResult {
                    fraction: 1.0,
                    end_pos: end,
                    ..TraceResult::default()
                };
            }

            // Pressing down: stop on the floor at z = 16.
            if start.z > 16.0 && end.z < 16.0 {
                let fraction = ((start.z - 16.0) / (start.z - end.z)).clamp(0.0, 1.0);
                return TraceResult {
                    fraction,
                    end_pos: start + (end - start) * fraction,
                    plane_normal: Vec3::new(0.0, 0.0, 1.0),
                    ..TraceResult::default()
                };
            }

            TraceResult {
                fraction: 1.0,
                end_pos: end,
                ..TraceResult::default()
            }
        }
    }

    /// Single blocking plane in front of the player.
    struct WallWorld;

    impl TraceWorld for WallWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            if end.x > 10.0 && start.x <= 10.0 {
                let fraction = ((10.0 - start.x) / (end.x - start.x)).clamp(0.0, 1.0);
                return TraceResult {
                    fraction,
                    end_pos: start + (end - start) * fraction,
                    plane_normal: Vec3::new(-1.0, 0.0, 0.0),
                    ..TraceResult::default()
                };
            }
            TraceResult {
                fraction: 1.0,
                end_pos: end,
                ..TraceResult::default()
            }
        }
    }

    fn params() -> WalkMoveParams {
        WalkMoveParams {
            forward_move: 320.0,
            ..WalkMoveParams::default()
        }
    }

    fn state<'a>(touched: &'a mut Vec<TraceResult>) -> WalkMoveState<'a> {
        WalkMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            up: Vec3::ZERO,
            touched,
        }
    }

    #[test]
    fn walk_move_crosses_empty_space() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        let result = walk_move(&params(), &mut player, &mut EmptyWorld);

        assert_vec(result.origin, Vec3::new(32.0, 0.0, 0.0));
        assert_vec(result.velocity, Vec3::new(320.0, 0.0, 0.0));
        assert!(touched.is_empty());
    }

    #[test]
    fn walk_move_stops_at_a_wall() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        let result = walk_move(&params(), &mut player, &mut WallWorld);

        assert_vec(result.origin, Vec3::new(10.0, 0.0, 0.0));
        assert_vec(result.velocity, Vec3::ZERO);
    }

    #[test]
    fn walk_move_steps_up_a_stair() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        let result = walk_move(&params(), &mut player, &mut StepWorld);

        assert_vec(result.origin, Vec3::new(32.0, 0.0, 16.0));
        assert_vec(result.up, Vec3::new(32.0, 0.0, 16.0));
        assert_eq!(result.velocity.z, 0.0);
    }

    #[test]
    fn walk_move_does_not_step_up_in_the_air() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        let params = WalkMoveParams {
            on_ground: false,
            ..params()
        };
        let result = walk_move(&params, &mut player, &mut WallWorld);

        assert_vec(result.origin, Vec3::ZERO);
        assert_vec(result.velocity, Vec3::new(320.0, 0.0, 0.0));
    }

    #[test]
    fn walk_move_does_not_step_up_during_a_water_jump() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        // A water jump keeps the current velocity: acceleration is disabled.
        player.velocity = Vec3::new(320.0, 0.0, 0.0);
        let params = WalkMoveParams {
            water_jump_time: 100.0,
            water_level: 1,
            ..params()
        };
        let result = walk_move(&params, &mut player, &mut WallWorld);

        assert_vec(result.origin, Vec3::ZERO);
        assert_vec(result.velocity, Vec3::new(320.0, 0.0, 0.0));
    }

    #[test]
    fn walk_move_adds_base_velocity() {
        let mut touched = Vec::new();
        let mut player = state(&mut touched);
        player.base_velocity = Vec3::new(0.0, 50.0, 0.0);
        let result = walk_move(&params(), &mut player, &mut EmptyWorld);

        assert_vec(result.velocity, Vec3::new(320.0, 50.0, 0.0));
        assert_vec(result.origin, Vec3::new(32.0, 5.0, 0.0));
    }
}
