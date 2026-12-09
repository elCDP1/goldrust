//! Ladder detection and climbing, ported from `PM_Ladder` and `PM_LadderMove`.
//!
//! A ladder is a brush entity whose `skin` is `CONTENTS_LADDER` and that the
//! engine also lists as a movement entity (`pmove->moveents`). Detection tests
//! the player hull against the model's point hull; climbing switches the
//! movement type to `MOVETYPE_FLY`, disables gravity and converts the intended
//! horizontal velocity into movement along the ladder plane.
//!
//! Jumping off a ladder sets the velocity to 270 units/s along the ladder face
//! normal and returns to `MOVETYPE_WALK`. Pressing against a ladder while
//! standing on the floor adds `MAX_CLIMB_SPEED` along the normal, so the player
//! can step away from it.
//!
//! Reference: `pm_shared.c` in hlsdk-portable. The ladder plane maths, the
//! button mapping and the duck multiplier are unchanged.

use hl_math::{Vec3, angle_vectors};

use crate::TraceResult;
use crate::bsp::BspModel;
use crate::collision::CollisionWorld;
use crate::duck::PLAYER_DUCKING_MULTIPLIER;
use crate::hull::{CONTENTS_EMPTY, CONTENTS_LADDER, CONTENTS_SOLID};
use crate::state::{
    FL_DUCKING, IN_BACK, IN_FORWARD, IN_JUMP, IN_MOVELEFT, IN_MOVERIGHT, MOVETYPE_FLY,
    MOVETYPE_NOCLIP, MOVETYPE_WALK, MoveWorld, PlayerState,
};

/// `MAX_CLIMB_SPEED`: ladder climb speed.
pub const MAX_CLIMB_SPEED: f32 = 200.0;

/// `PM_LadderMove` jump-off speed along the ladder normal.
pub const LADDER_JUMP_SPEED: f32 = 270.0;

/// Trace source that knows which entities are ladders.
pub trait LadderWorld: MoveWorld {
    /// `PM_Ladder`: the ladder whose point hull contains `origin`.
    fn find_ladder(&mut self, origin: Vec3) -> Option<usize>;

    /// `PM_GetModelBounds`.
    fn model_bounds(&self, entity: usize) -> Option<(Vec3, Vec3)>;

    /// `PM_TraceModel` with the point hull.
    fn trace_model(&self, entity: usize, start: Vec3, end: Vec3) -> TraceResult;
}

impl LadderWorld for CollisionWorld {
    fn find_ladder(&mut self, origin: Vec3) -> Option<usize> {
        for &index in &self.move_entities {
            let entity = self.entities.get(index)?;
            let model_index = entity.model?;
            if entity.skin != CONTENTS_LADDER {
                continue;
            }
            let model = self.models.get(model_index)?;
            let hull = model.hull(0)?;

            // `PM_HullForBsp` with `usehull = 2` (point hull): the offset is
            // the hull's clip minimum plus the entity origin. `PM_Ladder` does
            // not rotate the test point, even for a rotated brush.
            let offset = model.clip_mins(0) - PlayerState::hull_mins(2) + entity.origin;
            let test = origin - offset;

            if hull.point_contents(hull.first_clip_node, test) != CONTENTS_EMPTY {
                return Some(index);
            }
        }
        None
    }

    fn model_bounds(&self, entity: usize) -> Option<(Vec3, Vec3)> {
        let entity = self.entities.get(entity)?;
        let model_index = entity.model?;
        let model: &BspModel = self.models.get(model_index)?;
        Some(model.bounds())
    }

    fn trace_model(&self, entity: usize, start: Vec3, end: Vec3) -> TraceResult {
        CollisionWorld::trace_model(self, entity, start, end)
    }
}

/// Parameters of one ladder step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderMoveParams {
    /// `pmove->maxspeed`.
    pub max_speed: f32,
    /// `usercmd.buttons`.
    pub buttons: i32,
}

impl Default for LadderMoveParams {
    fn default() -> Self {
        Self {
            max_speed: 320.0,
            buttons: 0,
        }
    }
}

/// Moves the player along a ladder for one frame (`PM_LadderMove`).
///
/// The caller must have found `ladder` with [`LadderWorld::find_ladder`], as
/// `PM_PlayerMove` does.
pub fn ladder_move(
    params: &LadderMoveParams,
    ladder: usize,
    state: &mut PlayerState,
    world: &mut impl LadderWorld,
) {
    if state.movetype == MOVETYPE_NOCLIP {
        return;
    }

    let Some((model_mins, model_maxs)) = world.model_bounds(ladder) else {
        return;
    };
    let ladder_center = (model_mins + model_maxs) * 0.5;

    state.movetype = MOVETYPE_FLY;

    // On ladder: convert the movement to be relative to the ladder.
    let mut floor = state.origin;
    floor.z += state.player_mins().z - 1.0;
    let on_floor = world.point_contents(floor).0 == CONTENTS_SOLID;

    state.gravity = 0.0;

    let trace = world.trace_model(ladder, state.origin, ladder_center);
    if trace.fraction == 1.0 {
        // Not actually touching the ladder face this frame.
        return;
    }

    let basis = angle_vectors(state.angles);
    let mut forward = 0.0;
    let mut right = 0.0;
    let mut speed = MAX_CLIMB_SPEED;
    if speed > params.max_speed {
        speed = params.max_speed;
    }
    if state.flags & FL_DUCKING != 0 {
        speed *= PLAYER_DUCKING_MULTIPLIER;
    }

    // The original reads button bits, not the movement values.
    if params.buttons & IN_BACK != 0 {
        forward -= speed;
    }
    if params.buttons & IN_FORWARD != 0 {
        forward += speed;
    }
    if params.buttons & IN_MOVELEFT != 0 {
        right -= speed;
    }
    if params.buttons & IN_MOVERIGHT != 0 {
        right += speed;
    }

    let plane_normal = trace.plane_normal;

    if params.buttons & IN_JUMP != 0 {
        state.movetype = MOVETYPE_WALK;
        state.velocity = plane_normal * LADDER_JUMP_SPEED;
        return;
    }

    if forward == 0.0 && right == 0.0 {
        state.velocity = Vec3::ZERO;
        return;
    }

    // The player's intended velocity, in world space.
    let velocity = basis.forward * forward + basis.right * right;

    // Perpendicular inside the ladder plane: cross(up, normal).
    let (perp, _) = Vec3::new(0.0, 0.0, 1.0).cross(plane_normal).normalize();

    // Decompose the velocity into the ladder plane.
    let normal = velocity.dot(plane_normal);
    let cross = plane_normal * normal;
    let lateral = velocity - cross;

    // The part through the face becomes vertical movement along the ladder.
    let mut new_velocity = lateral - plane_normal.cross(perp) * normal;

    // On the ground and moving away from the ladder: push off it.
    if on_floor && normal > 0.0 {
        new_velocity += plane_normal * MAX_CLIMB_SPEED;
    }

    state.velocity = new_velocity;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::PhysEntity;
    use crate::hull::Hull;

    const EPS: f32 = 1.0e-4;

    fn assert_vec(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < EPS,
            "actual={actual:?} expected={expected:?}"
        );
    }

    /// Ladder model: the slab x in [-8, 8], y in [-2, 2], z in [0, 128].
    fn ladder_model() -> BspModel {
        let hull = Hull::box_hull(Vec3::new(-8.0, -2.0, 0.0), Vec3::new(8.0, 2.0, 128.0));
        let mut hulls: [Option<Hull>; 4] = [None, None, None, None];
        hulls[0] = Some(hull);
        BspModel::from_hulls(
            hulls,
            Vec3::new(-8.0, -2.0, 0.0),
            Vec3::new(8.0, 2.0, 128.0),
        )
    }

    fn world_with_ladder() -> (CollisionWorld, usize) {
        let mut world = CollisionWorld::empty();
        let model = world.add_model(ladder_model());
        let mut entity = PhysEntity::brush(model, Vec3::ZERO, Vec3::ZERO);
        entity.skin = CONTENTS_LADDER;
        entity.solid = 4; // SOLID_BSP
        let index = world.add_entity(entity);
        world.move_entities.push(index);
        (world, index)
    }

    fn player() -> PlayerState {
        PlayerState {
            origin: Vec3::new(0.0, 8.0, 40.0),
            angles: Vec3::ZERO, // facing +X
            on_ground: -1,
            ..PlayerState::default()
        }
    }

    #[test]
    fn find_ladder_ignores_a_point_far_from_the_brush() {
        let (mut world, _) = world_with_ladder();
        assert_eq!(world.find_ladder(Vec3::new(0.0, 200.0, 40.0)), None);
    }

    #[test]
    fn find_ladder_returns_the_entity_when_the_point_is_inside() {
        let (mut world, ladder) = world_with_ladder();
        assert_eq!(world.find_ladder(Vec3::new(0.0, 0.0, 40.0)), Some(ladder));
    }

    #[test]
    fn a_brush_without_the_ladder_skin_is_not_a_ladder() {
        let mut world = CollisionWorld::empty();
        let model = world.add_model(ladder_model());
        let mut entity = PhysEntity::brush(model, Vec3::ZERO, Vec3::ZERO);
        entity.skin = 0;
        let index = world.add_entity(entity);
        world.move_entities.push(index);

        assert_eq!(world.find_ladder(Vec3::new(0.0, 0.0, 40.0)), None);
    }

    #[test]
    fn climbing_forward_moves_up_the_ladder() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        // Look at the ladder (toward -Y) and press forward.
        state.angles = Vec3::new(0.0, -90.0, 0.0);
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        let params = LadderMoveParams {
            buttons: IN_FORWARD,
            ..LadderMoveParams::default()
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        assert_eq!(state.movetype, MOVETYPE_FLY);
        assert_eq!(state.gravity, 0.0);
        // Facing -Y, the plane normal is +Y, so forward motion becomes +Z.
        assert!(state.velocity.z > 0.0, "velocity {:?}", state.velocity);
        assert!((state.velocity.z - MAX_CLIMB_SPEED).abs() < EPS);
        assert!(state.velocity.y.abs() < EPS);
    }

    #[test]
    fn climbing_backwards_moves_down_the_ladder() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.angles = Vec3::new(0.0, -90.0, 0.0);
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        let params = LadderMoveParams {
            buttons: IN_BACK,
            ..LadderMoveParams::default()
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        assert!((state.velocity.z + MAX_CLIMB_SPEED).abs() < EPS);
    }

    #[test]
    fn no_input_holds_the_player_still_on_the_ladder() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        ladder_move(&LadderMoveParams::default(), ladder, &mut state, &mut world);

        assert_vec(state.velocity, Vec3::ZERO);
        assert_eq!(state.movetype, MOVETYPE_FLY);
    }

    #[test]
    fn jumping_off_sets_walk_movement_and_270_along_the_normal() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        let params = LadderMoveParams {
            buttons: IN_JUMP,
            ..LadderMoveParams::default()
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        assert_eq!(state.movetype, MOVETYPE_WALK);
        assert!((state.velocity.length() - LADDER_JUMP_SPEED).abs() < EPS);
        assert!(state.velocity.y.abs() > EPS, "jump must leave the ladder");
    }

    #[test]
    fn ladder_speed_is_capped_by_max_speed() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.angles = Vec3::new(0.0, -90.0, 0.0);
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        let params = LadderMoveParams {
            buttons: IN_FORWARD,
            max_speed: 80.0,
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        assert!((state.velocity.z - 80.0).abs() < EPS);
    }

    #[test]
    fn ducking_reduces_the_climb_speed() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.angles = Vec3::new(0.0, -90.0, 0.0);
        state.origin = Vec3::new(0.0, 4.0, 40.0);
        state.flags = FL_DUCKING;

        let params = LadderMoveParams {
            buttons: IN_FORWARD,
            ..LadderMoveParams::default()
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        let expected = MAX_CLIMB_SPEED * PLAYER_DUCKING_MULTIPLIER;
        assert!((state.velocity.z - expected).abs() < EPS);
    }

    #[test]
    fn standing_on_a_floor_pushes_the_player_away_from_the_ladder() {
        let (mut world, ladder) = world_with_ladder();
        let mut state = player();
        state.angles = Vec3::new(0.0, -90.0, 0.0);
        state.origin = Vec3::new(0.0, 4.0, 40.0);

        // A solid brush below the player, as `PM_PointContents` sees it: a
        // `SOLID_NOT` model whose `skin` is `CONTENTS_SOLID`.
        let solid_hull =
            Hull::box_hull(Vec3::new(-64.0, -64.0, -64.0), Vec3::new(64.0, 64.0, 100.0));
        let mut hulls: [Option<Hull>; 4] = [None, None, None, None];
        hulls[0] = Some(solid_hull);
        let floor_model = world.add_model(BspModel::from_hulls(
            hulls,
            Vec3::new(-64.0, -64.0, -64.0),
            Vec3::new(64.0, 64.0, 100.0),
        ));
        let mut floor = PhysEntity::brush(floor_model, Vec3::ZERO, Vec3::ZERO);
        floor.solid = 0; // SOLID_NOT: only special contents are read
        floor.skin = CONTENTS_SOLID;
        world.add_entity(floor);

        // Facing the ladder and pressing back moves away from it, which is
        // the case the original pushes off the floor for.
        let params = LadderMoveParams {
            buttons: IN_BACK,
            ..LadderMoveParams::default()
        };
        ladder_move(&params, ladder, &mut state, &mut world);

        // The push-off adds MAX_CLIMB_SPEED along +Y on top of the descent,
        // which is -MAX_CLIMB_SPEED in Z.
        assert!(
            (state.velocity.y - MAX_CLIMB_SPEED).abs() < 1.0e-3,
            "velocity {:?}",
            state.velocity
        );
        assert!((state.velocity.z + MAX_CLIMB_SPEED).abs() < 1.0e-3);
    }
}
