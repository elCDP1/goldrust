//! Ground and water classification, ported from `PM_CatagorizePosition`.
//!
//! The function checks water first, then traces two units down to find the
//! ground. A plane steeper than the `0.7` floor limit is not ground. When the
//! player is on something, a water jump is cancelled and the origin drops to
//! the trace end unless the player is in deep water.
//!
//! Reference: `pm_shared.c` in hlsdk-portable. The operation order, the
//! `180` upward-speed cut-off and the `0.7` limit are unchanged.

use hl_math::Vec3;

use crate::state::{MoveWorld, PlayerState};
use crate::{PM_NORMAL, add_to_touched, water::check_water};

/// Minimum Z of a plane normal that still counts as ground (`0.7`).
pub const MIN_WALK_NORMAL: f32 = 0.7;

/// Classifies the position (`PM_CatagorizePosition`).
///
/// Updates `origin`, `on_ground`, `water_level`, `water_type`,
/// `water_jump_time` and `base_velocity` in place, and records a touch when the
/// ground is an entity instead of the world.
pub fn categorize_position(state: &mut PlayerState, world: &mut impl MoveWorld) {
    // `PM_CheckWater` runs first so water detection is not delayed by the
    // trace that may snap the player to the floor.
    let water = check_water(
        &crate::water::CheckWaterParams {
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

    let point = Vec3::new(state.origin.x, state.origin.y, state.origin.z - 2.0);

    if state.velocity.z > 180.0 {
        // Shooting up really fast: definitely not on the ground.
        state.on_ground = -1;
    } else {
        let trace = world.player_trace(state.origin, point, PM_NORMAL, -1);

        if trace.plane_normal.z < MIN_WALK_NORMAL {
            state.on_ground = -1;
        } else {
            state.on_ground = trace.ent;
        }

        if state.on_ground != -1 {
            // On something: the water jump sequence is over.
            state.water_jump_time = 0.0;

            // Drop to the trace end, but not in deep water: there the snap
            // would stick the player to the bottom.
            if state.water_level < 2 && !trace.start_solid && !trace.all_solid {
                state.origin = trace.end_pos;
            }
        }

        // Standing on an entity other than the world: signal the touch.
        if trace.ent > 0 {
            add_to_touched(&mut state.touched, trace, state.velocity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TraceResult;
    use crate::TraceWorld;
    use crate::hull::{CONTENTS_EMPTY, CONTENTS_WATER};

    /// Floor at z = 0, water above z = 32.
    struct FloorWorld;

    impl MoveWorld for FloorWorld {}

    impl TraceWorld for FloorWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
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

        fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
            let contents = if point.z > 32.0 {
                CONTENTS_WATER
            } else {
                CONTENTS_EMPTY
            };
            (contents, contents)
        }
    }

    #[test]
    fn dry_player_on_a_floor_is_on_ground_and_snaps_down() {
        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, 0.5),
            velocity: Vec3::new(100.0, 0.0, 0.0),
            ..PlayerState::default()
        };
        categorize_position(&mut state, &mut FloorWorld);

        // The world is entity 0 in `physents`, so `onground` is 0, not -1.
        assert_eq!(state.on_ground, 0);
        // The Z snap moves the player onto the floor.
        assert!((state.origin.z - 0.0).abs() < 1.0e-6);
        assert_eq!(state.water_level, 0);
    }

    #[test]
    fn fast_upward_velocity_is_never_ground() {
        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, 0.0),
            velocity: Vec3::new(0.0, 0.0, 181.0),
            ..PlayerState::default()
        };
        categorize_position(&mut state, &mut FloorWorld);
        assert_eq!(state.on_ground, -1);
    }

    #[test]
    fn water_level_is_set_from_point_contents() {
        // The feet, the hull midpoint and the eyes are all above z = 32.
        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, 90.0),
            ..PlayerState::default()
        };
        categorize_position(&mut state, &mut FloorWorld);
        assert!(state.water_level > 0);
    }

    #[test]
    fn solid_floor_stops_the_down_snap() {
        struct SolidFloor;

        impl MoveWorld for SolidFloor {}

        impl TraceWorld for SolidFloor {
            fn player_trace(
                &mut self,
                start: Vec3,
                _end: Vec3,
                _flags: i32,
                _ignore_ent: i32,
            ) -> TraceResult {
                TraceResult {
                    all_solid: true,
                    start_solid: true,
                    fraction: 0.0,
                    end_pos: start,
                    plane_normal: Vec3::new(0.0, 0.0, 1.0),
                    ent: 0,
                    ..TraceResult::default()
                }
            }

            fn point_contents(&mut self, _point: Vec3) -> (i32, i32) {
                (CONTENTS_EMPTY, CONTENTS_EMPTY)
            }
        }

        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, 10.0),
            ..PlayerState::default()
        };
        categorize_position(&mut state, &mut SolidFloor);
        assert_eq!(state.origin.z, 10.0, "a stuck trace must not snap down");
        assert_eq!(state.on_ground, 0, "the trace reports entity 0");
        assert!(state.touched.is_empty());
    }
}
