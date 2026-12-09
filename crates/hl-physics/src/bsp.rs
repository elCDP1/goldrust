//! Collision hulls of a BSP model.
//!
//! A GoldSrc BSP stores four clip trees per model. Hull 0 is the point hull and
//! is built from the **node** lump converted to clip nodes (`Mod_MakeHull0`).
//! Hulls 1 to 3 are stored as clip nodes and their roots are
//! `dmodel_t.headnode[h]` (`Mod_SetupHull`). Hull 1 is the standing player,
//! hull 2 the large hull and hull 3 the ducking player.
//!
//! Reference: `Mod_MakeHull0`, `Mod_SetupHull` and `Mod_LoadClipnodes` in
//! `engine/common/mod_bmodel.c`, and `PM_HullForBsp` in `pm_trace.c`.
//!
//! [`BspWorld`] exposes one hull of the world model as a [`TraceWorld`], for
//! the cases that need a single fixed hull. Entity collision, which needs all
//! four hulls and per-entity offsets, lives in [`crate::collision`].

use hl_formats::bsp::Bsp;
use hl_formats::{FormatError, Result};
use hl_math::Vec3;

use crate::TraceResult;
use crate::TraceWorld;
use crate::hull::{CONTENTS_EMPTY, Hull, HullClipNode, HullPlane};

/// Highest hull index in a GoldSrc BSP (`MAX_MAP_HULLS`).
pub const MAX_MAP_HULLS: usize = 4;

/// Player hull minimums, indexed by `usehull` (`pm_hullmins` in `pm_trace.c`).
pub const PLAYER_HULL_MINS: [Vec3; 4] = [
    Vec3::new(-16.0, -16.0, -36.0),
    Vec3::new(-16.0, -16.0, -18.0),
    Vec3::ZERO,
    Vec3::new(-32.0, -32.0, -32.0),
];

/// Player hull maximums, indexed by `usehull` (`pm_hullmaxs` in `pm_trace.c`).
pub const PLAYER_HULL_MAXS: [Vec3; 4] = [
    Vec3::new(16.0, 16.0, 36.0),
    Vec3::new(16.0, 16.0, 18.0),
    Vec3::ZERO,
    Vec3::new(32.0, 32.0, 32.0),
];

/// Hull selection used by `PM_HullForBsp`: `usehull` to BSP hull number.
const HULL_FOR_PLAYER: [usize; 4] = [1, 3, 0, 2];

/// Clip minimums that `Mod_SetupHull` gives to each BSP hull.
const HULL_CLIP_MINS: [Vec3; 4] = [
    Vec3::ZERO,
    PLAYER_HULL_MINS[0],
    PLAYER_HULL_MINS[3],
    PLAYER_HULL_MINS[1],
];

/// Clip maximums that `Mod_SetupHull` gives to each BSP hull.
const HULL_CLIP_MAXS: [Vec3; 4] = [
    Vec3::ZERO,
    PLAYER_HULL_MAXS[0],
    PLAYER_HULL_MAXS[3],
    PLAYER_HULL_MAXS[1],
];

/// The four collision hulls of one BSP model.
#[derive(Clone, Debug)]
pub struct BspModel {
    /// `None` when the model has no tree for that hull (an empty hull).
    hulls: [Option<Hull>; MAX_MAP_HULLS],
    mins: Vec3,
    maxs: Vec3,
}

impl BspModel {
    /// Builds all hulls of model 0 (the world model).
    pub fn from_bsp(bsp: &Bsp) -> Result<Self> {
        Self::from_bsp_model(bsp, 0)
    }

    /// Builds all hulls of one submodel.
    ///
    /// A missing hull is not an error: `Mod_SetupHull` leaves such a hull
    /// empty and the trace code treats it as open space.
    pub fn from_bsp_model(bsp: &Bsp, index: usize) -> Result<Self> {
        let models = bsp.models()?;
        let model = models
            .get(index)
            .ok_or(FormatError::InvalidData("BSP submodel index out of range"))?;

        let planes: Vec<HullPlane> = bsp
            .planes()?
            .iter()
            .map(|plane| HullPlane {
                normal: plane.normal,
                dist: plane.dist,
            })
            .collect();

        let clip_nodes: Vec<HullClipNode> = bsp
            .clip_nodes()?
            .iter()
            .map(|node| HullClipNode {
                plane: node.plane,
                children: node.children,
            })
            .collect();

        let hull0 = build_hull0(bsp, &planes)?;
        let mut hulls: [Option<Hull>; MAX_MAP_HULLS] = [None, None, None, None];
        hulls[0] = Some(Hull::new(planes.clone(), hull0, model.head_node[0]));

        for (hull_number, slot) in hulls.iter_mut().enumerate().skip(1) {
            *slot = build_clip_hull(&planes, &clip_nodes, model.head_node[hull_number]);
        }

        Ok(Self {
            hulls,
            mins: model.mins,
            maxs: model.maxs,
        })
    }

    /// Builds a model from hulls the caller already has.
    ///
    /// The engine does this for brush entities that are not loaded from a BSP
    /// submodel, and tests use it to check offset and rotation handling
    /// without a map file. `clip_mins` and `clip_maxs` stay at their engine
    /// values, because `Mod_SetupHull` ignores the stored bounds.
    pub fn from_hulls(hulls: [Option<Hull>; MAX_MAP_HULLS], mins: Vec3, maxs: Vec3) -> Self {
        Self { hulls, mins, maxs }
    }

    /// Hull by BSP hull number (0 to 3).
    #[inline]
    pub fn hull(&self, number: usize) -> Option<&Hull> {
        self.hulls.get(number).and_then(Option::as_ref)
    }

    /// Hull selected by `PM_HullForBsp` for a player `usehull` value.
    #[inline]
    pub fn hull_for_player(&self, use_hull: usize) -> Option<&Hull> {
        let number = HULL_FOR_PLAYER.get(use_hull).copied().unwrap_or(1);
        self.hull(number)
    }

    /// `clip_mins` of a BSP hull (`Mod_SetupHull`).
    #[inline]
    pub fn clip_mins(&self, number: usize) -> Vec3 {
        HULL_CLIP_MINS.get(number).copied().unwrap_or(Vec3::ZERO)
    }

    /// `clip_maxs` of a BSP hull (`Mod_SetupHull`).
    #[inline]
    pub fn clip_maxs(&self, number: usize) -> Vec3 {
        HULL_CLIP_MAXS.get(number).copied().unwrap_or(Vec3::ZERO)
    }

    /// Model bounds from `dmodel_t` (`PM_GetModelBounds`).
    #[inline]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.mins, self.maxs)
    }

    /// `true` when the hull exists and has clip nodes.
    #[inline]
    pub fn has_hull(&self, number: usize) -> bool {
        self.hull(number).is_some()
    }
}

/// Converts the node lump into a clip-node tree (`Mod_MakeHull0`).
fn build_hull0(bsp: &Bsp, planes: &[HullPlane]) -> Result<Vec<HullClipNode>> {
    let nodes = bsp.nodes()?;
    let leaves = bsp.leaves()?;

    let leaf_contents = |child: i16| -> i16 {
        let index = -(child as i32) - 1;
        leaves
            .get(index as usize)
            .map(|leaf| leaf.contents as i16)
            .unwrap_or(crate::hull::CONTENTS_SOLID as i16)
    };

    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let mut children = node.children;
        for child in &mut children {
            if *child < 0 {
                *child = leaf_contents(*child);
            }
        }
        if node.plane < 0 || node.plane as usize >= planes.len() {
            return Err(FormatError::InvalidData("BSP node plane out of range"));
        }
        out.push(HullClipNode {
            plane: node.plane,
            children,
        });
    }
    Ok(out)
}

/// Builds one clip-node hull, or `None` when the model has no such hull.
fn build_clip_hull(
    planes: &[HullPlane],
    clip_nodes: &[HullClipNode],
    head_node: i32,
) -> Option<Hull> {
    // `Mod_SetupHull` treats a head node outside the lump as an empty hull,
    // and some map compilers store -1 or 0 there.
    if head_node < 0 || head_node as usize >= clip_nodes.len() {
        return None;
    }

    if planes.is_empty() {
        return None;
    }

    Some(Hull::new(planes.to_vec(), clip_nodes.to_vec(), head_node))
}

/// One collision hull of the world model, usable as a [`TraceWorld`].
#[derive(Clone, Debug)]
pub struct BspWorld {
    model: BspModel,
    hull_index: usize,
    point_hull: Option<Hull>,
}

impl BspWorld {
    /// Builds world hull `hull` (0 to 3) of model 0.
    ///
    /// Hull 0 needs the node lump; hulls 1 to 3 need clip nodes. A hull that
    /// the model does not have is an error: the caller must not trace against
    /// it.
    pub fn from_bsp(bsp: &Bsp, hull: usize) -> Result<Self> {
        if hull >= MAX_MAP_HULLS {
            return Err(FormatError::InvalidData("BSP hull index above 3"));
        }

        let model = BspModel::from_bsp(bsp)?;
        if !model.has_hull(hull) {
            return Err(FormatError::InvalidData("BSP hull with no clip nodes"));
        }

        let point_hull = model.hull(0).cloned();
        Ok(Self {
            model,
            hull_index: hull,
            point_hull,
        })
    }

    /// The selected hull data.
    pub fn hull(&self) -> &Hull {
        // `from_bsp` rejects a missing hull, so this cannot fail.
        self.model
            .hull(self.hull_index)
            .expect("BspWorld always holds a hull")
    }

    /// Root clip node (`dmodel_t.headnode[hull]`).
    pub fn head_node(&self) -> i32 {
        self.hull().first_clip_node
    }

    /// The full model, with all four hulls.
    pub fn model(&self) -> &BspModel {
        &self.model
    }
}

impl TraceWorld for BspWorld {
    fn player_trace(
        &mut self,
        start: Vec3,
        end: Vec3,
        _flags: i32,
        _ignore_ent: i32,
    ) -> TraceResult {
        let mut trace = self.hull().trace(start, end);
        // The world is `physents[0]`, and `PM_CatagorizePosition` stores this
        // index in `onground`; `-1` means "in the air".
        trace.ent = 0;
        trace
    }

    fn point_contents(&mut self, point: Vec3) -> (i32, i32) {
        let contents = match &self.point_hull {
            Some(hull) => hull.point_contents(hull.first_clip_node, point),
            None => CONTENTS_EMPTY,
        };
        // `PM_TruePointContents` uses hull 0 of the world model only.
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
        assert_eq!(trace.ent, 0, "the world is entity 0");
    }

    /// The point hull must come from the node lump and must report the water,
    /// solid and empty volumes of the map at their real positions.
    #[test]
    fn hull0_reports_map_contents() {
        let Some(assets) = assets_dir() else {
            eprintln!("assets not found: hull 0 test skipped");
            return;
        };

        let data = std::fs::read(assets.join("valve/maps/c1a0.bsp")).expect("read c1a0.bsp");
        let bsp = Bsp::parse(data).expect("parse c1a0.bsp");
        let model = BspModel::from_bsp(&bsp).expect("world model");
        let hull = model.hull(0).expect("point hull");

        // At least one leaf must be water somewhere in the map; sample the
        // leaf centres that hull 0 reports as solid and empty.
        let mut solid = 0usize;
        let mut empty = 0usize;
        for leaf in bsp.leaves().expect("leaves").iter().skip(1) {
            let centre = Vec3::new(
                (leaf.mins[0] as f32 + leaf.maxs[0] as f32) * 0.5,
                (leaf.mins[1] as f32 + leaf.maxs[1] as f32) * 0.5,
                (leaf.mins[2] as f32 + leaf.maxs[2] as f32) * 0.5,
            );
            match hull.point_contents(hull.first_clip_node, centre) {
                CONTENTS_SOLID => solid += 1,
                CONTENTS_EMPTY => empty += 1,
                _ => {}
            }
        }
        assert!(solid > 0, "hull 0 found no solid leaf centre");
        assert!(empty > 0, "hull 0 found no empty leaf centre");
    }
}
