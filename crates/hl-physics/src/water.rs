//! Water detection and water movement, ported from `pm_shared`.
//!
//! Covers `PM_InWater`, `PM_CheckWater` (water level, water type and water
//! currents) and `PM_WaterMove` (friction, acceleration and the step-height
//! move attempt). Ladders are not part of this unit.
//!
//! Reference: `pm_shared.c` in hlsdk-portable. The 0.8 speed scale, the
//! 60 units/s sink drift and the `stepsize + 1` probe are unchanged.

use hl_math::Vec3;

use crate::hull::{
    CONTENTS_CURRENT_0, CONTENTS_CURRENT_DOWN, CONTENTS_EMPTY, CONTENTS_TRANSLUCENT, CONTENTS_WATER,
};
use crate::{FlyMoveState, MOVETYPE_WALK, PM_NORMAL, TraceResult, TraceWorld, fly_move};

/// `true` when the water level covers more than the feet (`PM_InWater`).
#[inline]
pub fn in_water(water_level: i32) -> bool {
    water_level > 1
}

/// Inputs of [`check_water`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckWaterParams {
    pub origin: Vec3,
    /// Player hull minimum (`player_mins[usehull]`).
    pub player_mins: Vec3,
    /// Player hull maximum (`player_maxs[usehull]`).
    pub player_maxs: Vec3,
    /// Eye offset from the origin (`view_ofs`).
    pub view_offset: Vec3,
}

/// Result of [`check_water`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterCheck {
    /// 0 dry, 1 feet, 2 waist, 3 eyes.
    pub water_level: i32,
    /// `CONTENTS_WATER`, `CONTENTS_SLIME`, `CONTENTS_LAVA` or empty.
    pub water_type: i32,
    /// Base velocity with the water current added.
    pub base_velocity: Vec3,
}

/// Sets the water level and type from the contents at the feet, the middle and
/// the eyes (`PM_CheckWater`). Water currents change the base velocity.
pub fn check_water(
    params: &CheckWaterParams,
    base_velocity: Vec3,
    world: &mut impl TraceWorld,
) -> WaterCheck {
    let mut point = Vec3::new(
        params.origin.x + (params.player_mins.x + params.player_maxs.x) * 0.5,
        params.origin.y + (params.player_mins.y + params.player_maxs.y) * 0.5,
        params.origin.z + params.player_mins.z + 1.0,
    );

    let mut result = WaterCheck {
        water_level: 0,
        water_type: CONTENTS_EMPTY,
        base_velocity,
    };

    let (contents, true_contents) = world.point_contents(point);
    if is_water(contents) {
        result.water_type = contents;
        result.water_level = 1;

        let height = params.player_mins.z + params.player_maxs.z;
        let height_over_two = height * 0.5;

        // Midpoint of the player hull.
        point.z = params.origin.z + height_over_two;
        let (contents, _) = world.point_contents(point);
        if is_water(contents) {
            result.water_level = 2;

            // Eye position.
            point.z = params.origin.z + params.view_offset.z;
            let (contents, _) = world.point_contents(point);
            if is_water(contents) {
                result.water_level = 3;
            }
        }

        // A water current pushes the base velocity. The deeper, the stronger.
        if (CONTENTS_CURRENT_DOWN..=CONTENTS_CURRENT_0).contains(&true_contents) {
            const CURRENT_TABLE: [[f32; 3]; 6] = [
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [-1.0, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
            ];
            let index = (CONTENTS_CURRENT_0 - true_contents) as usize;
            let current = CURRENT_TABLE[index];
            result.base_velocity +=
                Vec3::new(current[0], current[1], current[2]) * (50.0 * result.water_level as f32);
        }
    }

    result
}

#[inline]
fn is_water(contents: i32) -> bool {
    contents <= CONTENTS_WATER && contents > CONTENTS_TRANSLUCENT
}

/// Inputs of [`water_move`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterMoveParams {
    /// View forward vector. The full 3D vector is used.
    pub forward: Vec3,
    /// View right vector. The full 3D vector is used.
    pub right: Vec3,
    pub forward_move: f32,
    pub side_move: f32,
    /// `usercmd.upmove`.
    pub up_move: f32,
    pub max_speed: f32,
    /// `movevars.accelerate`.
    pub accelerate: f32,
    /// `movevars.friction`.
    pub friction: f32,
    /// Player friction multiplier (`pmove->friction`).
    pub player_friction: f32,
    pub frametime: f32,
    pub step_size: f32,
    pub bounce: f32,
    /// `true` when `onground != -1`.
    pub on_ground: bool,
}

impl Default for WaterMoveParams {
    fn default() -> Self {
        Self {
            forward: Vec3::new(1.0, 0.0, 0.0),
            right: Vec3::new(0.0, 1.0, 0.0),
            forward_move: 0.0,
            side_move: 0.0,
            up_move: 0.0,
            max_speed: 320.0,
            accelerate: 10.0,
            friction: 4.0,
            player_friction: 1.0,
            frametime: 0.1,
            step_size: 18.0,
            bounce: 1.0,
            on_ground: true,
        }
    }
}

/// Mutable state used by [`water_move`].
pub struct WaterMoveState<'a> {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub base_velocity: Vec3,
    pub touched: &'a mut Vec<TraceResult>,
}

/// Result of [`water_move`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterMoveResult {
    pub origin: Vec3,
    pub velocity: Vec3,
}

/// Moves a swimming player for one frame (`PM_WaterMove`).
pub fn water_move(
    params: &WaterMoveParams,
    state: &mut WaterMoveState<'_>,
    world: &mut impl TraceWorld,
) -> WaterMoveResult {
    let mut wish_velocity = Vec3::new(
        params.forward.x * params.forward_move + params.right.x * params.side_move,
        params.forward.y * params.forward_move + params.right.y * params.side_move,
        params.forward.z * params.forward_move + params.right.z * params.side_move,
    );

    // Sink when there is no input; otherwise swim up by `upmove`.
    if params.forward_move == 0.0 && params.side_move == 0.0 && params.up_move == 0.0 {
        wish_velocity.z -= 60.0;
    } else {
        wish_velocity.z += params.up_move;
    }

    let (wish_dir, mut wish_speed) = wish_velocity.normalize();
    if wish_speed > params.max_speed {
        wish_speed = params.max_speed;
    }
    // Water movement is a little slower than ground movement.
    wish_speed *= 0.8;

    let mut velocity = state.velocity + state.base_velocity;

    // Water friction, relative to the current speed.
    let mut newspeed = 0.0;
    let speed = velocity.length();
    if speed != 0.0 {
        newspeed = speed - params.frametime * speed * params.friction * params.player_friction;
        if newspeed < 0.0 {
            newspeed = 0.0;
        }
        velocity = velocity * (newspeed / speed);
    }

    if wish_speed >= 0.1 {
        let add_speed = wish_speed - newspeed;
        if add_speed > 0.0 {
            let mut accel_speed =
                params.accelerate * wish_speed * params.frametime * params.player_friction;
            if accel_speed > add_speed {
                accel_speed = add_speed;
            }
            velocity += wish_dir * accel_speed;
        }
    }

    // Assume a stair or a slope: press down from one step height above.
    let dest = state.origin + velocity * params.frametime;
    let mut start = dest;
    start.z += params.step_size + 1.0;
    let trace = world.player_trace(start, dest, PM_NORMAL, -1);

    if !trace.start_solid && !trace.all_solid {
        state.origin = trace.end_pos;
        state.velocity = velocity;
        return WaterMoveResult {
            origin: state.origin,
            velocity,
        };
    }

    let mut fly = FlyMoveState {
        origin: state.origin,
        velocity,
        frametime: params.frametime,
        movetype: MOVETYPE_WALK,
        on_ground: params.on_ground,
        player_friction: params.player_friction,
        bounce: params.bounce,
        touched: state.touched,
    };
    let result = fly_move(&mut fly, world);
    state.origin = result.origin;
    state.velocity = result.velocity;
    WaterMoveResult {
        origin: result.origin,
        velocity: result.velocity,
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

    /// World where everything below `water_z` is water and the rest is empty.
    struct WaterWorld {
        water_z: f32,
        contents: i32,
    }

    impl TraceWorld for WaterWorld {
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

        fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
            let contents = if point.z < self.water_z {
                self.contents
            } else {
                CONTENTS_EMPTY
            };
            (contents, contents)
        }
    }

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

    fn check_params(origin: Vec3) -> CheckWaterParams {
        CheckWaterParams {
            origin,
            player_mins: Vec3::new(-16.0, -16.0, -36.0),
            player_maxs: Vec3::new(16.0, 16.0, 36.0),
            view_offset: Vec3::new(0.0, 0.0, 28.0),
        }
    }

    #[test]
    fn water_levels_follow_feet_middle_and_eyes() {
        let mut world = WaterWorld {
            water_z: 0.0,
            contents: CONTENTS_WATER,
        };

        let feet = check_water(&check_params(Vec3::ZERO), Vec3::ZERO, &mut world);
        assert_eq!(feet.water_level, 1);
        assert_eq!(feet.water_type, CONTENTS_WATER);
        assert!(!in_water(feet.water_level));

        let waist = check_water(
            &check_params(Vec3::new(0.0, 0.0, -10.0)),
            Vec3::ZERO,
            &mut world,
        );
        assert_eq!(waist.water_level, 2);
        assert!(in_water(waist.water_level));

        let eyes = check_water(
            &check_params(Vec3::new(0.0, 0.0, -40.0)),
            Vec3::ZERO,
            &mut world,
        );
        assert_eq!(eyes.water_level, 3);
    }

    #[test]
    fn dry_player_has_no_water_type() {
        let mut world = WaterWorld {
            water_z: -10_000.0,
            contents: CONTENTS_WATER,
        };
        let check = check_water(&check_params(Vec3::ZERO), Vec3::ZERO, &mut world);
        assert_eq!(check.water_level, 0);
        assert_eq!(check.water_type, CONTENTS_EMPTY);
        assert!(!in_water(check.water_level));
    }

    #[test]
    fn water_current_pushes_the_base_velocity() {
        let mut world = WaterWorld {
            water_z: 10_000.0,
            contents: CONTENTS_CURRENT_0,
        };
        let check = check_water(&check_params(Vec3::ZERO), Vec3::ZERO, &mut world);
        assert_eq!(check.water_level, 3);
        assert_vec(check.base_velocity, Vec3::new(150.0, 0.0, 0.0));
    }

    #[test]
    fn water_move_sinks_without_input() {
        let mut touched = Vec::new();
        let mut state = WaterMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            touched: &mut touched,
        };
        let result = water_move(&WaterMoveParams::default(), &mut state, &mut EmptyWorld);

        // 60 units/s drift, scaled by 0.8 and accelerated in one frame.
        assert_vec(result.velocity, Vec3::new(0.0, 0.0, -48.0));
        assert_vec(result.origin, Vec3::new(0.0, 0.0, -4.8));
    }

    #[test]
    fn water_move_swims_up_with_upmove() {
        let mut touched = Vec::new();
        let mut state = WaterMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            touched: &mut touched,
        };
        let params = WaterMoveParams {
            up_move: 200.0,
            ..WaterMoveParams::default()
        };
        let result = water_move(&params, &mut state, &mut EmptyWorld);

        // 200 * 0.8 = 160 units/s upwards.
        assert!(result.velocity.z > 0.0);
        assert_vec(result.velocity, Vec3::new(0.0, 0.0, 160.0));
    }

    #[test]
    fn water_move_keeps_3d_forward_component() {
        let mut touched = Vec::new();
        let mut state = WaterMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            touched: &mut touched,
        };
        let params = WaterMoveParams {
            forward: Vec3::new(1.0, 0.0, 1.0).normalize().0,
            forward_move: 320.0,
            ..WaterMoveParams::default()
        };
        let result = water_move(&params, &mut state, &mut EmptyWorld);

        assert!(result.velocity.z > 0.0);
        assert!(result.velocity.x > 0.0);
    }
}
