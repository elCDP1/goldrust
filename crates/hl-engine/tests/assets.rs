//! Real-installation tests for `hl-engine`.
//!
//! They use the user's own Half-Life copy through `HL_ASSETS_DIR` or `assets/`.
//! When the assets are absent every test prints a skip message and returns:
//! a skip is not verification.

use std::path::{Path, PathBuf};

use hl_engine::{Config, Engine};

fn assets_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("HL_ASSETS_DIR") {
        let path = PathBuf::from(dir);
        if path.join("valve/maps").is_dir() {
            return Some(path);
        }
    }
    let fallback = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    fallback.join("valve/maps").is_dir().then_some(fallback)
}

#[test]
fn opens_the_installation_and_lists_the_maps() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: engine installation test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let maps = engine.maps();
    assert!(
        maps.len() > 100,
        "expected the full campaign, found {}",
        maps.len()
    );
    assert!(maps.contains(&"c1a0".to_string()));
    assert!(engine.vfs().read_map("c1a0").unwrap().is_some());
    assert!(
        engine
            .vfs()
            .read("maps/does-not-exist.bsp")
            .unwrap()
            .is_none()
    );
}

#[test]
fn loads_a_real_map_with_entities_and_collision() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: engine map test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");

    assert!(map.entities().len() > 100, "entity lump too small");
    assert!(!map.spawns().is_empty(), "no player start");
    assert!(map.first_spawn().is_some());
    assert!(map.brush_models() > 1);
    assert!(map.brush_entities() > 30, "brush entities missing");
    assert!(map.textures() > 0);

    // The spawn is above the floor and inside the map.
    let spawn = map.first_spawn().unwrap();
    assert!(spawn.z < 0.0 && spawn.z > -1000.0);
}
