//! Trace world backed by the collision hull of a BSP model.
//!
//! The BSP stores four clip-node trees per model: hull 0 for points, hull 1 for
//! the standing player, hull 2 for the ducking player and hull 3 for the large
//! hull. Each tree uses the shared plane and clip-node lumps, and
//! `dmodel_t.headnode[hull]` is its root. This adapter turns one of those trees
//! into a [`crate::Hull`] and exposes it as a [`TraceWorld`].
//!
//! Reference: `Mod_SetupHull` and `Mod_LoadClipnodes` in
//! `engine/common/mod_bmodel.c`, and `PM_HullForBsp` in `pm_trace.c`. For the
//! world model the trace offset is zero, because the hull minimum equals the
//! player minimum of the same hull.

use hl_formats::bsp::Bsp;
use hl_formats::{FormatError, Result};
use hl_math::Vec3;

use crate::TraceResult;
use crate::TraceWorld;
use crate::hull::{Hull, HullClipNode, HullPlane};

/// Highest hull index in a GoldSrc BSP (`MAX_MAP_HULLS`).
pub const MAX_MAP_HULLS: usize = 4;

/// A BSP collision hull, usable as a [`TraceWorld`].
#[derive(Clone, Debug)]
pub struct BspWorld {
    hull: Hull,
    /// Hull 0 (point hull) for `PM_PointContents` queries.
    point_hull: Hull,
    head_node: i32,
}

impl BspWorld {
    /// Builds the world hull `hull` (0 to 3) of model 0.
    ///
    /// A hull with no clip nodes (an empty or missing hull) is an error: the
    /// caller must not trace against it.
    pub fn from_bsp(bsp: &Bsp, hull: usize) -> Result<Self> {
        if hull >= MAX_MAP_HULLS {
            return Err(FormatError::InvalidData("BSP hull index above 3"));
        }

        let models = bsp.models()?;
        let model = models
            .first()
            .ok_or(FormatError::InvalidData("BSP with no models"))?;

        let planes = bsp.planes()?;
        let clip_nodes = bsp.clip_nodes()?;

        let hull_data = build_hull(&planes, &clip_nodes, model.head_node[hull])?;
        let point_hull = build_hull(&planes, &clip_nodes, model.head_node[0])?;

        Ok(Self {
            hull: hull_data,
            point_hull,
            head_node: model.head_node[hull],
        })
    }

    /// The hull data.
    pub fn hull(&self) -> &Hull {
        &self.hull
    }

    /// Root clip node (`dmodel_t.headnode[hull]`).
    pub fn head_node(&self) -> i32 {
        self.head_node
    }
}

fn build_hull(
    planes: &[hl_formats::bsp::Plane],
    clip_nodes: &[hl_formats::bsp::ClipNode],
    head_node: i32,
) -> Result<Hull> {
    if head_node < 0 || head_node as usize >= clip_nodes.len() {
        return Err(FormatError::InvalidData("BSP hull with no clip nodes"));
    }

    let planes = planes
        .iter()
        .map(|plane| HullPlane {
            normal: plane.normal,
            dist: plane.dist,
        })
        .collect();

    let clip_nodes = clip_nodes
        .iter()
        .map(|node| HullClipNode {
            plane: node.plane,
            children: node.children,
        })
        .collect();

    Ok(Hull::new(planes, clip_nodes, head_node))
}

impl TraceWorld for BspWorld {
    fn player_trace(
        &mut self,
        start: Vec3,
        end: Vec3,
        _flags: i32,
        _ignore_ent: i32,
    ) -> TraceResult {
        let mut trace = self.hull.trace(start, end);
        trace.ent = -1;
        trace
    }

    fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
        let contents = self.point_hull.point_contents(0, point);
        // The world model has no separate `true` contents lump.
        (contents, contents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PM_NORMAL;
    use crate::hull::CONTENTS_SOLID;
    use std::path::{Path, PathBuf};

    const EPS: f32 = 1.0e-4;

    fn assets_dir() -> Option<PathBuf> {
        if let Ok(dir) = std::env::var("HL_ASSETS_DIR") {
            let path = PathBuf::from(dir);
            if path.is_dir() {
                return Some(path);
            }
        }
        let fallback = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        fallback.is_dir().then_some(fallback)
    }

    /// Returns the origin of the first `classname` entity in a BSP entity lump.
    fn entity_origin(entities: &str, classname: &str) -> Option<Vec3> {
        for block in entities.split('{').skip(1) {
            let block = block.split('}').next().unwrap_or("");
            let values: Vec<&str> = block.split('"').skip(1).step_by(2).map(str::trim).collect();

            // `origin` normally comes before `classname` in a block.
            let mut found = None;
            let mut origin = None;
            for pair in values.chunks_exact(2) {
                match pair[0] {
                    "classname" => found = Some(pair[1]),
                    "origin" => {
                        let mut parts = pair[1].split_whitespace();
                        let x = parts.next()?.parse::<f32>().ok()?;
                        let y = parts.next()?.parse::<f32>().ok()?;
                        let z = parts.next()?.parse::<f32>().ok()?;
                        origin = Some(Vec3::new(x, y, z));
                    }
                    _ => {}
                }
            }
            if found == Some(classname) {
                return origin;
            }
        }
        None
    }

    #[test]
    fn c1a0_hulls_build_and_the_player_stands_on_a_floor() {
        let Some(assets) = assets_dir() else {
            eprintln!("assets not found: BSP hull test skipped");
            return;
        };

        let data = std::fs::read(assets.join("valve/maps/c1a0.bsp")).expect("read c1a0.bsp");
        let bsp = Bsp::parse(data).expect("parse c1a0.bsp");

        // All four hulls of the world model must build.
        for hull in 0..MAX_MAP_HULLS {
            BspWorld::from_bsp(&bsp, hull).unwrap_or_else(|error| panic!("hull {hull}: {error}"));
        }

        let Some(origin) = entity_origin(&bsp.entities(), "info_player_start") else {
            eprintln!("c1a0 has no info_player_start: trace test skipped");
            return;
        };

        let mut world = BspWorld::from_bsp(&bsp, 1).expect("standing hull");
        assert_ne!(
            world.hull().point_contents(world.head_node(), origin),
            CONTENTS_SOLID,
            "spawn origin {origin:?} is inside a solid"
        );

        let start = origin + Vec3::new(0.0, 0.0, 32.0);
        let end = origin - Vec3::new(0.0, 0.0, 128.0);
        let trace = world.player_trace(start, end, PM_NORMAL, -1);

        assert!(!trace.start_solid, "trace started in a solid");
        assert!(trace.fraction < 1.0, "trace did not reach the floor");
        assert!(
            trace.plane_normal.z > 0.7,
            "impact is not a floor: {:?}",
            trace.plane_normal
        );
        assert!((trace.end_pos.z - end.z).abs() > EPS);
        assert_eq!(trace.ent, -1);
    }
}
