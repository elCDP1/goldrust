//! Hull collision against BSP clip nodes, ported from `PM_RecursiveHullCheck`.
//!
//! A hull is a BSP tree of clip nodes over a plane array. Negative leaf values
//! are `CONTENTS_*` values; node 0 is the root when `first_clip_node` is zero.
//! The engine builds hull 1, 2 and 3 for the three player sizes, and a box hull
//! for entities. This module works on plain plane and clip-node arrays, so a BSP
//! can feed it directly and tests can build small hulls by hand.
//!
//! Reproduced from `engine/common/pm_trace.c` in Xash3D FWGS:
//! `PM_HullPointContents` and `PM_RecursiveHullCheck`. The split epsilon, the
//! side selection and the back-up loop keep the original order.

use hl_math::Vec3;

use crate::TraceResult;

/// Empty contents leaf value (`CONTENTS_EMPTY`).
pub const CONTENTS_EMPTY: i32 = -1;
/// Solid contents leaf value (`CONTENTS_SOLID`).
pub const CONTENTS_SOLID: i32 = -2;
/// Water leaf value (`CONTENTS_WATER`).
pub const CONTENTS_WATER: i32 = -3;
/// Slime leaf value (`CONTENTS_SLIME`).
pub const CONTENTS_SLIME: i32 = -4;
/// Lava leaf value (`CONTENTS_LAVA`).
pub const CONTENTS_LAVA: i32 = -5;
/// Sky leaf value (`CONTENTS_SKY`).
pub const CONTENTS_SKY: i32 = -6;
/// Origin leaf value (`CONTENTS_ORIGIN`).
pub const CONTENTS_ORIGIN: i32 = -7;
/// Clip leaf value (`CONTENTS_CLIP`).
pub const CONTENTS_CLIP: i32 = -8;
/// Water current towards +X (`CONTENTS_CURRENT_0`).
pub const CONTENTS_CURRENT_0: i32 = -9;
/// Water current towards +Y (`CONTENTS_CURRENT_90`).
pub const CONTENTS_CURRENT_90: i32 = -10;
/// Water current towards -X (`CONTENTS_CURRENT_180`).
pub const CONTENTS_CURRENT_180: i32 = -11;
/// Water current towards -Y (`CONTENTS_CURRENT_270`).
pub const CONTENTS_CURRENT_270: i32 = -12;
/// Water current upwards (`CONTENTS_CURRENT_UP`).
pub const CONTENTS_CURRENT_UP: i32 = -13;
/// Water current downwards (`CONTENTS_CURRENT_DOWN`).
pub const CONTENTS_CURRENT_DOWN: i32 = -14;
/// Lowest value that still counts as water (`CONTENTS_TRANSLUCENT`).
pub const CONTENTS_TRANSLUCENT: i32 = -15;

/// No custom contents (`CONTENTS_NONE` in `world.h`).
pub const CONTENTS_NONE: i32 = 0;
/// Ladder brush contents (`CONTENTS_LADDER`).
pub const CONTENTS_LADDER: i32 = -16;

/// Distance kept from a plane at a split (`DIST_EPSILON`).
pub const DIST_EPSILON: f32 = 0.03125;

/// Plane of a hull (`mplane_t` without the cached fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullPlane {
    pub normal: Vec3,
    pub dist: f32,
}

impl HullPlane {
    /// Signed distance from `point` to the plane (`PlaneDiff`).
    #[inline]
    pub fn distance(&self, point: Vec3) -> f32 {
        self.normal.dot(point) - self.dist
    }
}

/// Collision node (`dclipnode_t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HullClipNode {
    pub plane: i32,
    /// Children: negative values are contents.
    pub children: [i16; 2],
}

/// A collision hull: planes, clip nodes and the root node.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub planes: Vec<HullPlane>,
    pub clip_nodes: Vec<HullClipNode>,
    pub first_clip_node: i32,
}

impl Hull {
    /// Creates a hull from a plane and clip-node table.
    pub fn new(
        planes: Vec<HullPlane>,
        clip_nodes: Vec<HullClipNode>,
        first_clip_node: i32,
    ) -> Self {
        Self {
            planes,
            clip_nodes,
            first_clip_node,
        }
    }

    /// Builds the six-node box hull that the engine uses for entities
    /// (`PM_HullForBox` and `box_clipnodes16`). The inside is solid.
    pub fn box_hull(mins: Vec3, maxs: Vec3) -> Self {
        let planes = vec![
            HullPlane {
                normal: Vec3::new(1.0, 0.0, 0.0),
                dist: maxs.x,
            },
            HullPlane {
                normal: Vec3::new(1.0, 0.0, 0.0),
                dist: mins.x,
            },
            HullPlane {
                normal: Vec3::new(0.0, 1.0, 0.0),
                dist: maxs.y,
            },
            HullPlane {
                normal: Vec3::new(0.0, 1.0, 0.0),
                dist: mins.y,
            },
            HullPlane {
                normal: Vec3::new(0.0, 0.0, 1.0),
                dist: maxs.z,
            },
            HullPlane {
                normal: Vec3::new(0.0, 0.0, 1.0),
                dist: mins.z,
            },
        ];

        let clip_nodes = vec![
            HullClipNode {
                plane: 0,
                children: [CONTENTS_EMPTY as i16, 1],
            },
            HullClipNode {
                plane: 1,
                children: [2, CONTENTS_EMPTY as i16],
            },
            HullClipNode {
                plane: 2,
                children: [CONTENTS_EMPTY as i16, 3],
            },
            HullClipNode {
                plane: 3,
                children: [4, CONTENTS_EMPTY as i16],
            },
            HullClipNode {
                plane: 4,
                children: [CONTENTS_EMPTY as i16, 5],
            },
            HullClipNode {
                plane: 5,
                children: [CONTENTS_SOLID as i16, CONTENTS_EMPTY as i16],
            },
        ];

        Self::new(planes, clip_nodes, 0)
    }

    /// `true` when the model has no tree for this hull.
    ///
    /// `Mod_SetupHull` leaves such a hull with no planes, and
    /// `PM_RecursiveHullCheck` treats it as open space.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.clip_nodes.is_empty() || self.planes.is_empty()
    }

    /// Contents at a point, given a starting node (`PM_HullPointContents`).
    ///
    /// An out-of-range node index returns [`CONTENTS_SOLID`], so corrupt data
    /// stops the player instead of reading outside the table. An empty hull
    /// has no contents, like the original.
    pub fn point_contents(&self, mut node: i32, point: Vec3) -> i32 {
        if self.is_empty() {
            return CONTENTS_EMPTY;
        }

        while node >= 0 {
            let Some(clip) = self.clip_nodes.get(node as usize) else {
                return CONTENTS_SOLID;
            };
            let Some(plane) = self.planes.get(clip.plane as usize) else {
                return CONTENTS_SOLID;
            };
            let side = usize::from(plane.distance(point) < 0.0);
            node = clip.children[side] as i32;
        }
        node
    }

    /// Traces a line from `start` to `end` through the hull.
    pub fn trace(&self, start: Vec3, end: Vec3) -> TraceResult {
        let mut trace = TraceResult {
            all_solid: !self.is_empty(),
            end_pos: end,
            fraction: 1.0,
            ..TraceResult::default()
        };

        if self.is_empty() {
            return trace;
        }

        self.recursive_hull_check(self.first_clip_node, 0.0, 1.0, start, end, &mut trace);
        trace
    }

    fn recursive_hull_check(
        &self,
        mut num: i32,
        p1f: f32,
        p2f: f32,
        p1: Vec3,
        p2: Vec3,
        trace: &mut TraceResult,
    ) -> bool {
        loop {
            if num < 0 {
                if num != CONTENTS_SOLID {
                    trace.all_solid = false;
                } else {
                    trace.start_solid = true;
                }
                return true;
            }

            let Some(clip) = self.clip_nodes.get(num as usize) else {
                trace.start_solid = true;
                return true;
            };
            let Some(plane) = self.planes.get(clip.plane as usize) else {
                trace.start_solid = true;
                return true;
            };
            let children = clip.children;

            let t1 = plane.distance(p1);
            let t2 = plane.distance(p2);

            if t1 >= 0.0 && t2 >= 0.0 {
                num = children[0] as i32;
                continue;
            }
            if t1 < 0.0 && t2 < 0.0 {
                num = children[1] as i32;
                continue;
            }

            // Put the cross point DIST_EPSILON units on the near side.
            let side = usize::from(t1 < 0.0);
            let mut frac = if side == 1 {
                (t1 + DIST_EPSILON) / (t1 - t2)
            } else {
                (t1 - DIST_EPSILON) / (t1 - t2)
            };
            if frac.is_nan() || frac < 0.0 {
                frac = 0.0;
            }
            if frac > 1.0 {
                frac = 1.0;
            }

            let mut midf = p1f + (p2f - p1f) * frac;
            let mut mid = p1 + (p2 - p1) * frac;

            // Move up to the node.
            if !self.recursive_hull_check(children[side] as i32, p1f, midf, p1, mid, trace) {
                return false;
            }

            // If the other side of the node is not solid, go past it.
            if self.point_contents(children[side ^ 1] as i32, mid) != CONTENTS_SOLID {
                return self.recursive_hull_check(
                    children[side ^ 1] as i32,
                    midf,
                    p2f,
                    mid,
                    p2,
                    trace,
                );
            }

            if trace.all_solid {
                return false;
            }

            // The other side is solid: this is the impact point.
            if side == 0 {
                trace.plane_normal = plane.normal;
            } else {
                trace.plane_normal = -plane.normal;
            }

            // Back the point out of the solid, as the original does.
            while self.point_contents(self.first_clip_node, mid) == CONTENTS_SOLID {
                frac -= 0.1;
                if frac.is_nan() || frac < 0.0 {
                    trace.fraction = midf;
                    trace.end_pos = mid;
                    return false;
                }
                midf = p1f + (p2f - p1f) * frac;
                mid = p1 + (p2 - p1) * frac;
            }

            trace.fraction = midf;
            trace.end_pos = mid;
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1.0e-4;

    fn box16() -> Hull {
        Hull::box_hull(Vec3::new(-16.0, -16.0, -16.0), Vec3::new(16.0, 16.0, 16.0))
    }

    #[test]
    fn point_contents_inside_is_solid_and_outside_is_empty() {
        let hull = box16();
        assert_eq!(hull.point_contents(0, Vec3::ZERO), CONTENTS_SOLID);
        assert_eq!(
            hull.point_contents(0, Vec3::new(15.0, 0.0, 0.0)),
            CONTENTS_SOLID
        );
        assert_eq!(
            hull.point_contents(0, Vec3::new(17.0, 0.0, 0.0)),
            CONTENTS_EMPTY
        );
        assert_eq!(
            hull.point_contents(0, Vec3::new(0.0, 0.0, -100.0)),
            CONTENTS_EMPTY
        );
    }

    #[test]
    fn trace_from_outside_hits_the_box_face() {
        let hull = box16();
        let trace = hull.trace(Vec3::new(100.0, 0.0, 0.0), Vec3::new(-100.0, 0.0, 0.0));

        assert!(!trace.all_solid);
        assert!(!trace.start_solid);
        assert!((trace.plane_normal - Vec3::new(1.0, 0.0, 0.0)).length() < EPS);
        // (100 - 16 - 0.03125) / 200
        assert!((trace.fraction - 0.419_843_75).abs() < EPS);
        assert!((trace.end_pos.x - 16.031_25).abs() < EPS);
    }

    #[test]
    fn trace_inside_reports_start_solid() {
        let hull = box16();
        let trace = hull.trace(Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0));
        assert!(trace.start_solid);
    }

    #[test]
    fn trace_through_empty_space_reaches_the_end() {
        let hull = box16();
        let start = Vec3::new(100.0, 100.0, 100.0);
        let end = Vec3::new(200.0, 200.0, 200.0);
        let trace = hull.trace(start, end);

        assert!(!trace.all_solid);
        assert!(!trace.start_solid);
        assert_eq!(trace.fraction, 1.0);
        assert_eq!(trace.end_pos, end);
    }

    #[test]
    fn out_of_range_node_is_solid() {
        let hull = box16();
        assert_eq!(hull.point_contents(1000, Vec3::ZERO), CONTENTS_SOLID);
    }
}
