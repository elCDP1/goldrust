//! Player ducking state, ported from `PM_Duck`, `PM_UnDuck`,
//! `PM_FixPlayerCrouchStuck` and `PM_ReduceTimers`.
//!
//! Ducking is a state machine, not a view-offset animation:
//!
//! - the first `IN_DUCK` press starts a 1000 ms timer and `bInDuck`;
//! - the hull changes to the duck hull when the timer has 600 ms or less
//!   (`TIME_TO_DUCK`), or immediately when the player is airborne;
//! - the view offset follows `PM_SplineFraction` while the hull is still the
//!   standing one;
//! - standing up traces with the standing hull first and stays ducked when
//!   the hull would start inside a solid, so a player can never stand up
//!   inside a ceiling;
//! - finishing a duck while on the ground moves the origin down by the hull
//!   difference and then resolves any overlap with
//!   `PM_FixPlayerCrouchStuck`.
//!
//! Reference: `pm_shared.c` in hlsdk-portable. As in the original,
//! `PM_Duck` re-categorizes the position after it changes the hull, which can
//! move the origin; that side effect is kept.
//!
//! The original also plays duck-land sound through `PM_PlaySound`; audio is an
//! engine boundary and stays outside this crate.

use hl_math::Vec3;

use crate::position::categorize_position;
use crate::state::{FL_DUCKING, IN_DUCK, MoveWorld, PlayerState, Usercmd};
use crate::{PM_NORMAL, spline_fraction};

/// `TIME_TO_DUCK`, in seconds.
pub const TIME_TO_DUCK: f32 = 0.4;
/// `VEC_HULL_MIN`: standing hull minimum Z.
pub const VEC_HULL_MIN: f32 = -36.0;
/// `VEC_DUCK_HULL_MIN`: ducking hull minimum Z.
pub const VEC_DUCK_HULL_MIN: f32 = -18.0;
/// `VEC_VIEW`: standing eye height.
pub const VEC_VIEW: f32 = 28.0;
/// `VEC_DUCK_VIEW`: ducking eye height.
pub const VEC_DUCK_VIEW: f32 = 12.0;
/// `PLAYER_DUCKING_MULTIPLIER`: crouch movement scale.
pub const PLAYER_DUCKING_MULTIPLIER: f32 = 0.333;
/// `STUCK_MOVEUP`: direction used to unstick after ducking.
pub const STUCK_MOVEUP: f32 = 1.0;
/// Number of attempts in `PM_FixPlayerCrouchStuck`.
pub const CROUCH_STUCK_TRIES: usize = 36;

/// `PM_ReduceTimers`: counts the duck timer down by the command duration.
pub fn reduce_timers(state: &mut PlayerState, msec: i32) {
    if state.duck_time > 0.0 {
        state.duck_time -= msec as f32;
        if state.duck_time < 0.0 {
            state.duck_time = 0.0;
        }
    }
}

/// Attempts to move the player out of a solid after a hull change
/// (`PM_FixPlayerCrouchStuck`).
///
/// Returns `true` when the player is free at the end.
pub fn fix_player_crouch_stuck(
    state: &mut PlayerState,
    direction: f32,
    world: &mut impl MoveWorld,
) -> bool {
    if !world.stuck_at(state.origin) {
        return true;
    }

    let original = state.origin;
    for _ in 0..CROUCH_STUCK_TRIES {
        state.origin.z += direction;
        if !world.stuck_at(state.origin) {
            return true;
        }
    }

    state.origin = original;
    false
}

/// Stands the player up (`PM_UnDuck`).
///
/// Returns `true` when the hull changed to the standing hull. When the
/// standing hull would start inside a solid the player stays ducked, which is
/// the ceiling rule of the original.
pub fn unduck(state: &mut PlayerState, world: &mut impl MoveWorld) -> bool {
    let mut new_origin = state.origin;

    if state.is_on_ground() {
        // Move the origin by the hull difference so the feet stay in place.
        new_origin += PlayerState::hull_mins(1) - PlayerState::hull_mins(0);
    }

    // First test with the current (ducked) hull.
    let trace = world.player_trace(new_origin, new_origin, PM_NORMAL, -1);
    if trace.start_solid {
        return false;
    }

    state.use_hull = 0;
    world.set_use_hull(0);

    // The hull changed: test again before committing the origin.
    let trace = world.player_trace(new_origin, new_origin, PM_NORMAL, -1);
    if trace.start_solid {
        state.use_hull = 1;
        world.set_use_hull(1);
        return false;
    }

    state.flags &= !FL_DUCKING;
    state.in_duck = false;
    state.view_offset.z = VEC_VIEW;
    state.duck_time = 0.0;
    state.origin = new_origin;

    // Ducking changes the origin, so the position must be classified again.
    categorize_position(state, world);
    true
}

/// Runs one duck step (`PM_Duck`).
///
/// `cmd` is modified in place: while ducked the original multiplies the three
/// movement values by [`PLAYER_DUCKING_MULTIPLIER`].
pub fn duck(cmd: &mut Usercmd, state: &mut PlayerState, world: &mut impl MoveWorld) {
    let buttons_changed = state.old_buttons ^ cmd.buttons;
    let button_pressed = buttons_changed & cmd.buttons;

    if cmd.buttons & IN_DUCK != 0 {
        state.old_buttons |= IN_DUCK;
    } else {
        state.old_buttons &= !IN_DUCK;
    }

    // The game can block ducking, and dead players stand up.
    if state.iuser3 || state.dead {
        if state.flags & FL_DUCKING != 0 {
            unduck(state, world);
        }
        return;
    }

    if state.flags & FL_DUCKING != 0 {
        cmd.forward_move *= PLAYER_DUCKING_MULTIPLIER;
        cmd.side_move *= PLAYER_DUCKING_MULTIPLIER;
        cmd.up_move *= PLAYER_DUCKING_MULTIPLIER;
    }

    if cmd.buttons & IN_DUCK == 0 && !state.in_duck && state.flags & FL_DUCKING == 0 {
        return;
    }

    if cmd.buttons & IN_DUCK != 0 {
        if button_pressed & IN_DUCK != 0 && state.flags & FL_DUCKING == 0 {
            // One second, so a super long jump still works.
            state.duck_time = 1000.0;
            state.in_duck = true;
        }

        let time = (1.0 - state.duck_time / 1000.0).max(0.0);

        if state.in_duck {
            // Finish ducking when the timer is low enough or in the air.
            if state.duck_time / 1000.0 <= 1.0 - TIME_TO_DUCK || !state.is_on_ground() {
                state.use_hull = 1;
                world.set_use_hull(1);
                state.view_offset.z = VEC_DUCK_VIEW;
                state.flags |= FL_DUCKING;
                state.in_duck = false;

                // Collision fudge of the original: move down by the hull
                // difference, then push out of any overlap.
                if state.is_on_ground() {
                    state.origin -= PlayerState::hull_mins(1) - PlayerState::hull_mins(0);
                    fix_player_crouch_stuck(state, STUCK_MOVEUP, &mut *world);
                    categorize_position(state, &mut *world);
                }
            } else {
                let more = VEC_DUCK_HULL_MIN - VEC_HULL_MIN;
                let duck_fraction = spline_fraction(time, 1.0 / TIME_TO_DUCK);
                state.view_offset.z =
                    (VEC_DUCK_VIEW - more) * duck_fraction + VEC_VIEW * (1.0 - duck_fraction);
            }
        }
    } else {
        unduck(state, world);
    }
}

/// Linear interpolation of the view offset used by the duck animation.
///
/// Exposed for tests and for the renderer, which reads `view_ofs` every frame.
pub fn duck_view_offset(start: Vec3, end: Vec3, fraction: f32) -> Vec3 {
    start + (end - start) * fraction
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TraceResult;
    use crate::TraceWorld;
    use crate::collision::{CollisionWorld, PhysEntity};

    /// Empty world: every trace reaches its end and nothing is solid.
    struct OpenWorld;

    impl MoveWorld for OpenWorld {}

    impl TraceWorld for OpenWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            let _ = start;
            TraceResult {
                fraction: 1.0,
                end_pos: end,
                ..TraceResult::default()
            }
        }
    }

    /// A ceiling from z = 20 to z = 40: the duck hull fits, the standing hull
    /// does not.
    fn low_ceiling_world() -> CollisionWorld {
        let mut world = CollisionWorld::empty();
        world.add_entity(PhysEntity::bbox(
            Vec3::new(0.0, 0.0, 30.0),
            Vec3::new(-64.0, -64.0, -10.0),
            Vec3::new(64.0, 64.0, 10.0),
        ));
        world
    }

    fn grounded_state() -> PlayerState {
        PlayerState {
            origin: Vec3::ZERO,
            on_ground: 0,
            ..PlayerState::default()
        }
    }

    #[test]
    fn first_press_starts_the_duck_timer() {
        let mut state = grounded_state();
        let mut cmd = Usercmd {
            buttons: IN_DUCK,
            ..Usercmd::default()
        };
        let mut world = OpenWorld;

        duck(&mut cmd, &mut state, &mut world);

        assert!(state.in_duck);
        assert_eq!(state.duck_time, 1000.0);
        assert_eq!(state.flags & FL_DUCKING, 0, "the hull changes later");
        assert_eq!(state.old_buttons & IN_DUCK, IN_DUCK);
    }

    #[test]
    fn hull_changes_once_the_timer_is_low_enough() {
        let mut state = grounded_state();
        state.in_duck = true;
        // The button is already held, so the press does not restart the timer.
        state.old_buttons = IN_DUCK;
        // 500 ms is below `1 - TIME_TO_DUCK`, so the hull changes now.
        // 600 ms sits on the float boundary of the original comparison.
        state.duck_time = 500.0;
        let mut cmd = Usercmd {
            buttons: IN_DUCK,
            ..Usercmd::default()
        };
        let mut world = OpenWorld;

        duck(&mut cmd, &mut state, &mut world);

        assert_eq!(state.use_hull, 1);
        assert_eq!(state.flags & FL_DUCKING, FL_DUCKING);
        assert!(!state.in_duck);
        assert_eq!(state.view_offset.z, VEC_DUCK_VIEW);
        // The origin moves down by the hull difference.
        assert!((state.origin.z - (VEC_HULL_MIN - VEC_DUCK_HULL_MIN)).abs() < 1.0e-4);
    }

    #[test]
    fn airborne_duck_finishes_immediately() {
        let mut state = PlayerState {
            in_duck: true,
            duck_time: 900.0,
            on_ground: -1,
            ..PlayerState::default()
        };
        let mut cmd = Usercmd {
            buttons: IN_DUCK,
            ..Usercmd::default()
        };
        let mut world = OpenWorld;

        duck(&mut cmd, &mut state, &mut world);

        assert_eq!(state.flags & FL_DUCKING, FL_DUCKING);
        assert_eq!(state.origin, Vec3::ZERO, "no ground snap while airborne");
    }

    #[test]
    fn unduck_stays_ducked_under_a_ceiling() {
        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, -18.0),
            on_ground: 0,
            use_hull: 1,
            flags: FL_DUCKING,
            view_offset: Vec3::new(0.0, 0.0, VEC_DUCK_VIEW),
            ..PlayerState::default()
        };
        let mut world = low_ceiling_world();

        let stood_up = unduck(&mut state, &mut world);

        assert!(!stood_up, "the standing hull does not fit");
        assert_eq!(state.use_hull, 1);
        assert_eq!(state.flags & FL_DUCKING, FL_DUCKING);
        assert_eq!(state.view_offset.z, VEC_DUCK_VIEW);
    }

    #[test]
    fn unduck_stands_up_with_room() {
        let mut state = PlayerState {
            origin: Vec3::new(0.0, 0.0, -18.0),
            on_ground: 0,
            use_hull: 1,
            flags: FL_DUCKING,
            view_offset: Vec3::new(0.0, 0.0, VEC_DUCK_VIEW),
            ..PlayerState::default()
        };
        let mut world = OpenWorld;

        let stood_up = unduck(&mut state, &mut world);

        assert!(stood_up);
        assert_eq!(state.use_hull, 0);
        assert_eq!(state.flags & FL_DUCKING, 0);
        assert_eq!(state.view_offset.z, VEC_VIEW);
        assert!((state.origin.z - 0.0).abs() < 1.0e-4);
    }

    #[test]
    fn duck_scales_movement_while_fully_ducked() {
        let mut state = grounded_state();
        state.use_hull = 1;
        state.flags = FL_DUCKING;
        state.view_offset.z = VEC_DUCK_VIEW;
        let mut cmd = Usercmd {
            buttons: IN_DUCK,
            forward_move: 300.0,
            side_move: 90.0,
            up_move: 30.0,
            ..Usercmd::default()
        };
        let mut world = OpenWorld;

        duck(&mut cmd, &mut state, &mut world);

        assert!((cmd.forward_move - 300.0 * PLAYER_DUCKING_MULTIPLIER).abs() < 1.0e-4);
        assert!((cmd.side_move - 90.0 * PLAYER_DUCKING_MULTIPLIER).abs() < 1.0e-4);
        assert!((cmd.up_move - 30.0 * PLAYER_DUCKING_MULTIPLIER).abs() < 1.0e-4);
    }

    #[test]
    fn view_offset_follows_the_spline_midway() {
        let mut state = grounded_state();
        state.in_duck = true;
        state.old_buttons = IN_DUCK;
        state.duck_time = 800.0; // time = 0.2 s, half of TIME_TO_DUCK
        let mut cmd = Usercmd {
            buttons: IN_DUCK,
            ..Usercmd::default()
        };
        let mut world = OpenWorld;

        duck(&mut cmd, &mut state, &mut world);

        // spline(0.5) = 0.5, so the offset is halfway between the duck and
        // standing eye heights, after the `fMore` correction.
        let expected = (VEC_DUCK_VIEW - 18.0) * 0.5 + VEC_VIEW * 0.5;
        assert!((state.view_offset.z - expected).abs() < 1.0e-4);
        assert_eq!(state.flags & FL_DUCKING, 0);
    }

    #[test]
    fn reduce_timers_does_not_go_below_zero() {
        let mut state = grounded_state();
        state.duck_time = 50.0;
        reduce_timers(&mut state, 100);
        assert_eq!(state.duck_time, 0.0);
    }
}
