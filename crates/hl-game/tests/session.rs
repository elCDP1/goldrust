//! Integrated headless session tests.

use std::path::{Path, PathBuf};

use hl_engine::{Config, Engine};
use hl_game::Session;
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
fn session_loads_a_map_and_runs_frames() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: session test skipped");
        return;
    };

    let mut session = Session::start(Config::new(&assets), "c1a0").expect("session");
    assert!(session.game().entities().len() > 100);
    assert_eq!(session.game().player().state.movetype, MOVETYPE_WALK);
    assert_eq!(session.clock().frame(), 0);

    let start = session.game().player_origin();
    let reports = session.run(10, |session| {
        session.game().player().command(50, 320.0, 0.0, 0.0, 0)
    });
    assert_eq!(reports.len(), 10);
    assert_eq!(session.clock().frame(), 10);
    assert!((session.clock().time() - 0.5).abs() < 1e-9);
    assert!((session.game().player_origin() - start).length() > 1.0);
}

#[test]
fn session_can_load_another_map() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: session test skipped");
        return;
    };

    let mut session = Session::start(Config::new(&assets), "c1a0").expect("session");
    session.load_map("c1a0").expect("reload");
    assert_eq!(session.map_name(), "c1a0");
    assert_eq!(session.clock().frame(), 0);
    let _ = Engine::start(Config::new(&assets)).unwrap();
}
