//! Headless game-loop test on the real first map.
//!
//! Skips with a message when the user's assets are absent. A skip is not
//! verification.

use std::path::{Path, PathBuf};

use hl_engine::{Config, Engine};
use hl_game::Game;
use hl_physics::state::MOVETYPE_WALK;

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
fn the_player_spawns_and_walks_on_c1a0() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: game-loop test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");
    let mut game = Game::new(&map).expect("game");

    assert!(game.entities().len() > 100);
    assert_eq!(game.player().state.movetype, MOVETYPE_WALK);
    assert_eq!(game.player().health, 100.0);

    let start = game.player_origin();
    let forward = 320.0;
    let reports = game.run(100, |game| game.player().command(50, forward, 0.0, 0.0, 0));

    assert_eq!(reports.len(), 100);
    // The player leaves the exact spawn point and stays inside the world.
    let last = reports.last().unwrap();
    assert!(
        (last.origin - start).length() > 100.0,
        "player did not move: {:?} -> {:?}",
        start,
        last.origin
    );
    // The spawn corridor has a moving door: by tick 100 the player can be in
    // the air again. It must never sink below the floor, and it must have been
    // on the ground during the run.
    assert!(last.origin.z > start.z - 64.0, "the player sank");
    assert!(
        reports.iter().any(|report| report.on_ground != -1),
        "the player never touched the ground"
    );
    assert_eq!(game.tick(), 100);
    assert!((game.time() - 5.0).abs() < 1.0e-6);
}

#[test]
fn the_c1a0_doorbars_door_moves_after_120_ticks() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: door test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");
    let mut game = Game::new(&map).expect("game");

    let door_id = game
        .door_entity_id("doorbars")
        .expect("doorbars door exists");
    let before = game.entities().get(door_id).expect("door entity").origin;

    let reports = game.run(120, |game| game.player().command(50, 0.0, 0.0, 0.0, 0));
    assert_eq!(reports.len(), 120);

    let after = game.entities().get(door_id).expect("door entity").origin;
    assert!(
        (after - before).length() > 0.1,
        "doorbars door did not move: {:?} -> {:?}",
        before,
        after
    );
}

#[test]
fn c1a0_func_buttons_are_loaded_and_solid() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: button test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");
    let game = Game::new(&map).expect("game");

    let ids = game.button_ids();
    assert!(
        ids.len() >= 3,
        "expected at least 3 func_button, got {}",
        ids.len()
    );
    for id in &ids {
        let entity = game.entities().get(*id).expect("button entity");
        assert_eq!(entity.classname, "func_button");
        assert_eq!(entity.solid, hl_game::Solid::Bsp);
    }
    // Solid brush entities must be present in the collision world.
    for id in &ids {
        let found = game
            .collision()
            .entities
            .iter()
            .any(|pe| pe.info == *id as i32);
        assert!(found, "button {} missing from collision world", id);
    }
}

#[test]
fn pressing_a_c1a0_button_fires_its_target() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: button test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");
    let mut game = Game::new(&map).expect("game");

    let before_pending = game.pending().len();
    for id in game.button_ids() {
        game.press_button(id);
    }
    // Every c1a0 func_button carries a target, and all of them are non-moving
    // (SF_BUTTON_DONTMOVE), so pressing them schedules their targets at once.
    assert!(
        game.pending().len() > before_pending,
        "pressing func_buttons did not schedule any target: {} -> {}",
        before_pending,
        game.pending().len()
    );
}

#[test]
fn c1a0_triggers_are_loaded() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: trigger test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a0").expect("c1a0");
    let game = Game::new(&map).expect("game");

    let ids = game.trigger_ids();
    assert!(
        ids.len() >= 10,
        "expected at least 10 triggers, got {}",
        ids.len()
    );
}

#[test]
fn c1a0_item_pickup_restores_health() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: item test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a2").expect("c1a2");
    let mut game = Game::new(&map).expect("game");

    let ids = game.item_ids();
    assert!(!ids.is_empty(), "expected pickup items on c1a0");
    let item_id = ids
        .iter()
        .copied()
        .find(|id| {
            game.entities()
                .get(*id)
                .map(|entity| entity.classname == "item_healthkit")
                .unwrap_or(false)
        })
        .expect("healthkit item");
    let item_origin = game.entities().get(item_id).unwrap().origin;

    game.player_mut().health = 50.0;
    game.player_mut().state.origin = item_origin;
    let before_health = game.player().health;
    let reports = game.run(1, |game| game.player().command(50, 0.0, 0.0, 0.0, 0));
    assert_eq!(reports.len(), 1);
    assert!(
        game.player().health > before_health,
        "health did not increase: {} -> {}",
        before_health,
        game.player().health
    );
    assert!(
        game.entities().get(item_id).is_none(),
        "picked item was not removed"
    );
}

#[test]
fn c1a2_hurt_trigger_damages_player() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: hurt trigger test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a2").expect("c1a2");

    let ids = {
        let game = Game::new(&map).expect("game");
        game.hurt_trigger_ids()
    };
    assert!(!ids.is_empty(), "expected hurt triggers");

    let mut changed = false;
    for id in ids {
        let mut game = Game::new(&map).expect("game");
        let center = game.hurt_trigger_center(id).expect("center");
        game.player_mut().health = 100.0;
        game.player_mut().state.origin = center;
        game.run(10, |game| game.player().command(50, 0.0, 0.0, 0.0, 0));
        if (game.player().health - 100.0).abs() > 0.001 {
            changed = true;
            break;
        }
    }
    assert!(changed, "no hurt trigger changed player health");
}

#[test]
fn c1a2_push_trigger_moves_player() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: push trigger test skipped");
        return;
    };

    let engine = Engine::start(Config::new(&assets)).expect("engine start");
    let map = engine.load_map("c1a2").expect("c1a2");

    let ids = {
        let game = Game::new(&map).expect("game");
        game.push_trigger_ids()
    };
    assert!(!ids.is_empty(), "expected push triggers");

    let mut moved = false;
    for id in ids {
        let mut game = Game::new(&map).expect("game");
        let center = game.push_trigger_center(id).expect("center");
        game.player_mut().state.origin = center;
        let reports = game.run(1, |game| game.player().command(50, 0.0, 0.0, 0.0, 0));
        let last = reports.last().unwrap();
        if last.velocity.length() > 0.01 || game.player().state.base_velocity.length() > 0.01 {
            moved = true;
            break;
        }
    }
    assert!(moved, "no push trigger changed player velocity");
}
