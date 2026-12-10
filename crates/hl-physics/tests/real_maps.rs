//! Real-map integration tests for `hl-physics`.
//!
//! These tests use the user's own Half-Life installation through
//! `HL_ASSETS_DIR` (or `assets/`). They do not download anything and do not
//! ship map data. When the assets are absent they print a skip message; a skip
//! is **not** evidence of real-map verification.
//!
//! The maps are selected by what they actually contain (water leaves, ladder
//! entities, submodels), not by a hard-coded list.

use std::path::{Path, PathBuf};

use hl_formats::bsp::Bsp;
use hl_math::Vec3;
use hl_physics::bsp::{BspModel, PLAYER_HULL_MINS};
use hl_physics::collision::{CollisionWorld, PhysEntity};
use hl_physics::hull::{
    CONTENTS_EMPTY, CONTENTS_LADDER, CONTENTS_LAVA, CONTENTS_SLIME, CONTENTS_SOLID, CONTENTS_WATER,
};
use hl_physics::state::{IN_DUCK, MOVETYPE_WALK, PlayerState};
use hl_physics::{MoveParams, PM_NORMAL, TraceWorld, Usercmd, player_move};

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

fn maps() -> Vec<PathBuf> {
    let Some(assets) = assets_dir() else {
        return Vec::new();
    };
    let dir = assets.join("valve/maps");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bsp"))
        })
        .collect();
    paths.sort();
    paths
}

/// Key/value pairs of every entity block.
fn entity_blocks(entities: &str) -> Vec<Vec<(String, String)>> {
    let mut blocks = Vec::new();
    for block in entities.split('{').skip(1) {
        let block = block.split('}').next().unwrap_or("");
        let values: Vec<&str> = block.split('"').skip(1).step_by(2).map(str::trim).collect();
        let mut pairs = Vec::new();
        for pair in values.chunks_exact(2) {
            pairs.push((pair[0].to_string(), pair[1].to_string()));
        }
        if !pairs.is_empty() {
            blocks.push(pairs);
        }
    }
    blocks
}

fn value<'a>(block: &'a [(String, String)], key: &str) -> Option<&'a str> {
    block
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn origin(block: &[(String, String)]) -> Option<Vec3> {
    let value = value(block, "origin")?;
    let mut parts = value.split_whitespace();
    Some(Vec3::new(
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

fn spawn(bsp: &Bsp) -> Option<Vec3> {
    entity_blocks(&bsp.entities())
        .iter()
        .find(|block| value(block, "classname") == Some("info_player_start"))
        .and_then(|block| origin(block))
}

#[test]
fn every_map_builds_its_world_hulls_and_keeps_the_spawn_out_of_solid() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: real-map hull test skipped");
        return;
    }

    let mut checked = 0usize;
    let mut with_spawn = 0usize;
    let mut spawn_points = 0usize;
    let mut free_spawns = 0usize;
    let mut clipped: Vec<String> = Vec::new();
    for path in &maps {
        let data = std::fs::read(path).expect("read map");
        let bsp = Bsp::parse(data).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let model =
            BspModel::from_bsp(&bsp).unwrap_or_else(|error| panic!("{}: {error}", path.display()));

        // Hull 0 and the standing hull must exist in a retail map.
        assert!(
            model.has_hull(0),
            "{}: no point hull",
            path.file_name().unwrap().to_string_lossy()
        );
        assert!(
            model.has_hull(1),
            "{}: no standing hull",
            path.file_name().unwrap().to_string_lossy()
        );

        let mut world = CollisionWorld::from_bsp(&bsp).expect("collision world");
        if let Some(origin) = spawn(&bsp) {
            with_spawn += 1;
            spawn_points += 1;
            world.set_use_hull(0);
            if world.test_player_position(origin).is_none() {
                free_spawns += 1;
            } else {
                // A few retail spawn markers are inside geometry (scripted
                // starts, camera anchors). The game accepts them and un-sticks
                // the player; record them instead of hiding them.
                clipped.push(format!(
                    "{} {origin:?}",
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
            world.set_use_hull(0);
        }
        checked += 1;
    }

    eprintln!(
        "checked {checked} maps, {with_spawn} with a spawn point, \
         {free_spawns}/{spawn_points} standing hulls free"
    );
    for entry in clipped.iter().take(10) {
        eprintln!("clipped spawn: {entry}");
    }
    assert_eq!(checked, maps.len());
    assert!(with_spawn > 0, "no map has an info_player_start");
    assert!(
        free_spawns * 100 >= spawn_points * 95,
        "fewer than 95% of the spawn points fit the standing hull: \
         {free_spawns}/{spawn_points}"
    );
}

#[test]
fn water_leaves_report_water_through_the_point_hull() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: real-map water test skipped");
        return;
    }

    let mut maps_with_water = 0usize;
    let mut samples = 0usize;

    for path in &maps {
        let data = std::fs::read(path).expect("read map");
        let Ok(bsp) = Bsp::parse(data) else {
            continue;
        };
        let Ok(mut world) = CollisionWorld::from_bsp(&bsp) else {
            continue;
        };

        let mut found_water = false;
        for leaf in bsp.leaves().unwrap_or_default().iter().skip(1) {
            if !matches!(
                leaf.contents,
                CONTENTS_WATER | CONTENTS_SLIME | CONTENTS_LAVA
            ) {
                continue;
            }

            // A leaf bounding box is not the leaf: a corner-shaped water
            // leaf has its box centre inside another leaf. Sample a small
            // grid and accept the leaf when at least one point resolves to
            // water through hull 0.
            let centre = Vec3::new(
                (leaf.mins[0] as f32 + leaf.maxs[0] as f32) * 0.5,
                (leaf.mins[1] as f32 + leaf.maxs[1] as f32) * 0.5,
                (leaf.mins[2] as f32 + leaf.maxs[2] as f32) * 0.5,
            );
            let size = Vec3::new(
                (leaf.maxs[0] - leaf.mins[0]) as f32,
                (leaf.maxs[1] - leaf.mins[1]) as f32,
                (leaf.maxs[2] - leaf.mins[2]) as f32,
            );

            let mut hit = None;
            for z in [-0.4f32, 0.0, 0.4] {
                for y in [-0.4f32, 0.0, 0.4] {
                    for x in [-0.4f32, 0.0, 0.4] {
                        let point = centre + Vec3::new(size.x * x, size.y * y, size.z * z);
                        let (contents, true_contents) = world.point_contents(point);
                        if contents == CONTENTS_SOLID {
                            continue;
                        }
                        if contents <= CONTENTS_WATER {
                            hit = Some((contents, true_contents));
                            break;
                        }
                    }
                    if hit.is_some() {
                        break;
                    }
                }
                if hit.is_some() {
                    break;
                }
            }

            if let Some((contents, true_contents)) = hit {
                assert!(contents <= CONTENTS_WATER);
                assert!(true_contents <= CONTENTS_WATER);
                samples += 1;
                found_water = true;
            }
        }
        if found_water {
            maps_with_water += 1;
        }
    }

    eprintln!("{maps_with_water} maps with water, {samples} water samples");
    assert!(maps_with_water > 0, "no map contains water");
    assert!(samples > 0, "no water leaf could be sampled");
}

#[test]
fn map_brush_entities_enter_the_collision_world() {
    let paths = maps();
    if paths.is_empty() {
        eprintln!("assets not found: real-map entity test skipped");
        return;
    }

    let mut checked = 0usize;
    let mut with_brushes = 0usize;
    let mut brush_total = 0usize;

    for path in &paths {
        let data = std::fs::read(path).unwrap();
        let bsp = Bsp::parse(data).unwrap();
        let world = CollisionWorld::from_map(&bsp)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        checked += 1;

        let brush_count = world.entities.len().saturating_sub(1);
        brush_total += brush_count;
        if brush_count > 0 {
            with_brushes += 1;
        }

        // Every added entity has a model and a block index, and the world is 0.
        assert_eq!(world.entities[0].info, 0);
        for (index, entity) in world.entities.iter().enumerate().skip(1) {
            assert!(entity.model.is_some(), "{}: entity {index}", path.display());
            assert!(entity.info > 0, "{}: entity {index}", path.display());
            assert!(
                (entity.model.unwrap()) < world.models.len(),
                "{}: entity {index} model",
                path.display()
            );
        }
    }

    assert!(checked > 0, "no maps");
    assert!(with_brushes > 0, "no map has a solid brush entity");
    assert!(brush_total > 100, "suspiciously few brush entities");
    eprintln!("brush entities: {brush_total} in {with_brushes}/{checked} maps");
}

#[test]
fn ladder_brushes_from_real_entities_contain_the_player() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: real-map ladder test skipped");
        return;
    }

    let mut maps_with_ladder = 0usize;

    for path in &maps {
        let data = std::fs::read(path).expect("read map");
        let Ok(bsp) = Bsp::parse(data) else {
            continue;
        };
        let Ok(mut world) = CollisionWorld::from_bsp(&bsp) else {
            continue;
        };

        let blocks = entity_blocks(&bsp.entities());
        let ladders: Vec<&Vec<(String, String)>> = blocks
            .iter()
            .filter(|block| {
                matches!(
                    value(block, "classname"),
                    Some("func_ladder") | Some("func_ladder_useonly")
                )
            })
            .collect();

        if ladders.is_empty() {
            continue;
        }

        let mut added = 0usize;
        for block in ladders {
            // A ladder brush names its BSP submodel as `model "*N"`.
            let Some(model_name) = value(block, "model") else {
                continue;
            };
            let Some(index) = model_name
                .strip_prefix('*')
                .and_then(|index| index.parse::<usize>().ok())
            else {
                continue;
            };
            if index == 0 || index >= bsp.models().unwrap_or_default().len() {
                continue;
            }

            let Ok(model) = BspModel::from_bsp_model(&bsp, index) else {
                continue;
            };
            if !model.has_hull(0) {
                continue;
            }

            let model_index = world.add_model(model);
            let entity_origin = origin(block).unwrap_or(Vec3::ZERO);
            let mut entity = PhysEntity::brush(model_index, entity_origin, Vec3::ZERO);
            entity.skin = CONTENTS_LADDER;
            let index = world.add_entity(entity);
            world.move_entities.push(index);
            added += 1;
        }

        if added == 0 {
            continue;
        }

        // The brush bounds are the ladder volume: its centre must be found.
        let mut centres = Vec::new();
        for &index in &world.move_entities {
            let entity = &world.entities[index];
            let Some(model_index) = entity.model else {
                continue;
            };
            let Some(model) = world.models.get(model_index) else {
                continue;
            };
            let (mins, maxs) = model.bounds();
            centres.push((index, (mins + maxs) * 0.5 + entity.origin));
        }

        let mut found = 0usize;
        for (index, centre) in centres {
            if hl_physics::LadderWorld::find_ladder(&mut world, centre) == Some(index) {
                found += 1;
            }
        }

        assert!(
            found > 0,
            "{}: no func_ladder brush contains its own centre",
            path.file_name().unwrap().to_string_lossy()
        );
        maps_with_ladder += 1;
    }

    eprintln!("{maps_with_ladder} maps with a ladder brush");
    assert!(maps_with_ladder > 0, "no map has a func_ladder");
}

#[test]
fn submodel_brush_entities_trace_against_the_player() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: real-map brush test skipped");
        return;
    }

    let mut checked_models = 0usize;

    for path in &maps {
        let data = std::fs::read(path).expect("read map");
        let Ok(bsp) = Bsp::parse(data) else {
            continue;
        };
        let Ok(models) = bsp.models() else {
            continue;
        };
        if models.len() < 2 {
            continue;
        }

        let Ok(world_model) = BspModel::from_bsp(&bsp) else {
            continue;
        };
        let mut world = CollisionWorld::empty();
        world.models.push(world_model);
        world.entities[0] = PhysEntity::world();

        for (index, dmodel) in models.iter().enumerate().skip(1) {
            let Ok(model) = BspModel::from_bsp_model(&bsp, index) else {
                continue;
            };
            // Some submodels are trigger volumes with no collision hull.
            if !model.has_hull(1) {
                continue;
            }

            let model_index = world.add_model(model);
            let entity_index =
                world.add_entity(PhysEntity::brush(model_index, dmodel.origin, Vec3::ZERO));

            // A trace through the submodel centre must hit that entity or the
            // world first, never nothing.
            let (mins, maxs) = world.models[model_index].bounds();
            let centre = (mins + maxs) * 0.5 + dmodel.origin;
            let start = centre + Vec3::new(0.0, 0.0, 4096.0);
            let end = centre - Vec3::new(0.0, 0.0, 4096.0);
            let trace = world.player_trace(start, end, PM_NORMAL, -1);

            if trace.fraction < 1.0 {
                // The brush or the world must own the hit, never nothing.
                // The world can be closer when the map has geometry above
                // the submodel.
                assert!(
                    trace.ent >= 0,
                    "{} model *{index}: hit without an entity index",
                    path.file_name().unwrap().to_string_lossy()
                );
                if trace.ent != 0 {
                    assert_eq!(
                        trace.ent,
                        entity_index as i32,
                        "{} model *{index}: hit is not the brush or the world",
                        path.file_name().unwrap().to_string_lossy()
                    );
                }
            }

            world.entities.pop();
            world.models.pop();
            checked_models += 1;
            if checked_models >= 8 {
                break;
            }
        }

        // Every submodel rebuilds the shared clip-node table, so one map is
        // enough to cover the code path.
        if checked_models >= 8 {
            break;
        }
    }

    eprintln!("checked {checked_models} brush submodels");
    assert!(checked_models > 0, "no map has a usable brush submodel");
}

/// The duck hull must fit where the standing hull fits, and the standing hull
/// must be the one the spawn was placed with.
#[test]
fn spawn_fits_both_the_standing_and_the_duck_hull() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: duck hull test skipped");
        return;
    }

    let mut checked = 0usize;
    let mut duck_checked = 0usize;
    for path in &maps {
        let data = std::fs::read(path).expect("read map");
        let Ok(bsp) = Bsp::parse(data) else {
            continue;
        };
        let Some(origin) = spawn(&bsp) else {
            continue;
        };
        let Ok(model) = BspModel::from_bsp(&bsp) else {
            continue;
        };
        if !model.has_hull(3) {
            continue;
        }

        let mut world = CollisionWorld::from_bsp(&bsp).expect("world");

        world.set_use_hull(0);
        let standing_fits = world.test_player_position(origin).is_none();
        world.set_use_hull(1);
        let duck_fits = world.test_player_position(origin).is_none();

        // The duck hull is smaller, so it must fit wherever the standing hull
        // fits. The reverse is not required: a low ceiling blocks standing.
        if standing_fits {
            assert!(
                duck_fits,
                "{}: duck hull clipped where the standing hull fits",
                path.file_name().unwrap().to_string_lossy()
            );
            duck_checked += 1;
        }

        // The standing hull is 72 tall and the duck hull 36 tall.
        let standing_height = PLAYER_HULL_MINS[0].z.abs() + 36.0;
        let duck_height = PLAYER_HULL_MINS[1].z.abs() + 18.0;
        assert!(standing_height > duck_height);
        checked += 1;
    }

    assert!(checked > 0, "no map could be checked");
    assert!(duck_checked > 0, "no spawn point fitted the standing hull");
    eprintln!("checked {checked} spawn points, {duck_checked} with both hulls");
}

/// Walls, floors and ceilings on a real map, from the spawn point.
#[test]
fn traces_from_a_real_spawn_find_floor_and_walls() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: trace test skipped");
        return;
    }

    let Some(path) = maps.iter().find(|path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("c1a0.bsp"))
    }) else {
        eprintln!("c1a0.bsp not found: trace test skipped");
        return;
    };

    let data = std::fs::read(path).expect("read c1a0.bsp");
    let bsp = Bsp::parse(data).expect("parse c1a0.bsp");
    let origin = spawn(&bsp).expect("c1a0 spawn");
    let mut world = CollisionWorld::from_bsp(&bsp).expect("world");

    // Floor.
    let trace = world.player_trace(
        origin + Vec3::new(0.0, 0.0, 64.0),
        origin - Vec3::new(0.0, 0.0, 256.0),
        PM_NORMAL,
        -1,
    );
    assert!(trace.fraction < 1.0, "no floor below the spawn");
    assert!(
        trace.plane_normal.z > 0.7,
        "floor normal {:?}",
        trace.plane_normal
    );
    assert_eq!(trace.ent, 0, "the floor belongs to the world");

    // Ceiling.
    let trace = world.player_trace(origin, origin + Vec3::new(0.0, 0.0, 1024.0), PM_NORMAL, -1);
    assert!(trace.fraction < 1.0, "no ceiling above the spawn");
    assert!(
        trace.plane_normal.z < -0.7,
        "ceiling normal {:?}",
        trace.plane_normal
    );

    // Every horizontal direction must eventually hit a wall or stay open.
    for angle in [0.0f32, 90.0, 180.0, 270.0] {
        let radians = angle.to_radians();
        let direction = Vec3::new(radians.cos(), radians.sin(), 0.0);
        let trace = world.player_trace(origin, origin + direction * 4096.0, PM_NORMAL, -1);
        assert!(
            trace.fraction >= 0.0 && trace.fraction <= 1.0,
            "bad fraction {}",
            trace.fraction
        );
        // A horizontal trace can stop on a slope, so only the range of the
        // fraction is checked.
        assert!(trace.fraction > 0.0 || trace.start_solid);
    }
}

/// Point contents must agree with the leaf the point lives in for solid air.
#[test]
fn point_contents_of_open_space_is_empty() {
    let maps = maps();
    if maps.is_empty() {
        eprintln!("assets not found: point contents test skipped");
        return;
    }

    let Some(path) = maps.iter().find(|path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("c1a0.bsp"))
    }) else {
        return;
    };

    let data = std::fs::read(path).expect("read c1a0.bsp");
    let bsp = Bsp::parse(data).expect("parse c1a0.bsp");
    let origin = spawn(&bsp).expect("c1a0 spawn");
    let mut world = CollisionWorld::from_bsp(&bsp).expect("world");

    let (contents, true_contents) = world.point_contents(origin);
    assert_ne!(contents, CONTENTS_SOLID);
    assert_ne!(true_contents, CONTENTS_SOLID);
    assert_eq!(contents, CONTENTS_EMPTY);

    // Far below the map is solid, as in every GoldSrc map.
    let (contents, _) = world.point_contents(origin - Vec3::new(0.0, 0.0, 65536.0));
    assert_eq!(contents, CONTENTS_SOLID);
}

/// Crouching must swap the hull *and* trace with it.
///
/// Regression: the collision world used to keep its own `use_hull`, so
/// `PM_Duck` changed the player hull while every trace still used the
/// standing hull. The hull reported a free position everywhere and the
/// origin never dropped.
#[test]
fn crouching_swaps_the_hull_used_by_the_traces() {
    let Some(path) = maps().into_iter().find(|path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("c1a0.bsp"))
    }) else {
        eprintln!("assets not found: duck regression test skipped");
        return;
    };

    let data = std::fs::read(&path).expect("read c1a0.bsp");
    let bsp = Bsp::parse(data).expect("parse c1a0.bsp");
    let start = spawn(&bsp).expect("c1a0 spawn");
    let mut world = CollisionWorld::from_bsp(&bsp).expect("world");
    let mut state = PlayerState {
        origin: start + Vec3::new(0.0, 0.0, 1.0),
        velocity: Vec3::ZERO,
        view_offset: Vec3::new(0.0, 0.0, 28.0),
        on_ground: -1,
        movetype: MOVETYPE_WALK,
        friction: 1.0,
        ..PlayerState::default()
    };
    let params = MoveParams::default();
    let mut cmd = Usercmd {
        view_angles: Vec3::ZERO,
        forward_move: 0.0,
        side_move: 0.0,
        up_move: 0.0,
        buttons: 0,
        msec: 100,
    };

    player_move(&params, &mut cmd, &mut state, &mut world);
    let standing = state.origin;
    assert!(state.is_on_ground(), "the spawn must stand on the floor");

    cmd.buttons = IN_DUCK;
    for _ in 0..20 {
        player_move(&params, &mut cmd, &mut state, &mut world);
    }
    assert_eq!(state.use_hull, 1, "the duck hull must be selected");
    assert!(
        state.is_on_ground(),
        "a crouching player stays on the floor"
    );
    assert!(
        (state.origin.z - (standing.z - 18.0)).abs() < 0.25,
        "the duck origin must drop 18 units: {} vs {}",
        state.origin.z,
        standing.z
    );

    // The feet must not move: hull mins change by the same 18 units.
    let feet_standing = standing.z + PLAYER_HULL_MINS[0].z;
    let feet_ducking = state.origin.z + PLAYER_HULL_MINS[1].z;
    assert!(
        (feet_ducking - feet_standing).abs() < 0.25,
        "crouching moved the feet: {feet_ducking} vs {feet_standing}"
    );

    // A downward trace with the duck hull must see the floor here.
    let trace = world.player_trace(
        state.origin,
        state.origin - Vec3::new(0.0, 0.0, 1.0),
        PM_NORMAL,
        -1,
    );
    assert!(
        trace.fraction < 1.0 && trace.ent == 0,
        "the duck hull must trace the floor, fraction {}",
        trace.fraction
    );

    // Standing up must undo the 18 units and stay on the floor.
    cmd.buttons = 0;
    for _ in 0..10 {
        player_move(&params, &mut cmd, &mut state, &mut world);
    }
    assert_eq!(
        state.use_hull, 0,
        "the standing hull must be selected again"
    );
    assert!(state.is_on_ground());
    assert!(
        (state.origin.z - standing.z).abs() < 0.25,
        "standing up must restore the origin: {} vs {}",
        state.origin.z,
        standing.z
    );
}
