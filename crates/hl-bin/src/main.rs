//! `hl-rs`: headless Rust engine and game tools.
//!
//! Every command runs Rust code on the user's own installation. None of them
//! starts the original engine or the original game library:
//!
//! ```text
//! hl-rs info     --assets DIR [--game valve]
//! hl-rs map      --assets DIR --map NAME
//! hl-rs trace    --assets DIR --map NAME --from X Y Z --to X Y Z [--duck]
//! hl-rs simulate --assets DIR --map NAME [--ticks N] [--forward F]
//!                [--bhop] [--yaw Y] [--csv]
//! ```
//!
//! `simulate` runs the Rust game loop: map load, entity table, player spawn and
//! one `PM_Move` per tick. It is a movement simulation, not a playable
//! campaign: no AI, weapons, doors or triggers.

#![deny(unsafe_op_in_unsafe_fn)]

use std::collections::BTreeMap;
use std::process::ExitCode;

use hl_engine::{Config, Engine, Map};
use hl_math::Vec3;
use hl_physics::TraceWorld;
use hl_physics::bsp::{PLAYER_HULL_MAXS, PLAYER_HULL_MINS};
use hl_physics::state::IN_JUMP;

fn usage() -> &'static str {
    "usage:\n\
     \x20 hl-rs info     --assets DIR [--game valve]\n\
     \x20 hl-rs map      --assets DIR --map NAME\n\
     \x20 hl-rs trace    --assets DIR --map NAME --from X Y Z --to X Y Z [--duck]\n\
     \x20 hl-rs simulate --assets DIR --map NAME [--ticks N] [--forward F] [--bhop] [--yaw Y] [--csv]\n\
     \n\
     DIR is the folder that contains valve/ (HL_ASSETS_DIR)."
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

fn number<T: std::str::FromStr>(flag_name: &str, value: Option<&str>) -> Result<T, String> {
    value
        .ok_or_else(|| format!("{flag_name} needs a value"))?
        .parse()
        .map_err(|_| format!("{flag_name}: bad number"))
}

fn vector(args: &[String], name: &str) -> Result<Vec3, String> {
    let index = args
        .iter()
        .position(|arg| arg == name)
        .ok_or_else(|| format!("{name} needs three numbers"))?;
    let parse = |offset: usize| -> Result<f32, String> {
        args.get(index + offset)
            .ok_or_else(|| format!("{name} needs three numbers"))?
            .parse()
            .map_err(|_| format!("{name}: bad number"))
    };
    Ok(Vec3::new(parse(1)?, parse(2)?, parse(3)?))
}

fn engine(args: &[String]) -> Result<Engine, String> {
    let assets = flag(args, "--assets").ok_or("--assets DIR is required")?;
    let game_dir = flag(args, "--game").unwrap_or("valve");
    Engine::start(Config::with_game_dir(assets, game_dir)).map_err(|error| error.to_string())
}

fn load_map(args: &[String]) -> Result<Map, String> {
    let engine = engine(args)?;
    let name = flag(args, "--map").ok_or("--map NAME is required")?;
    engine.load_map(name).map_err(|error| error.to_string())
}

fn command_info(args: &[String]) -> Result<(), String> {
    let engine = engine(args)?;
    let maps = engine.maps();
    let vfs = engine.vfs();
    println!("game directory: {}", vfs.install().game_path().display());
    println!("pak archives:   {}", vfs.pak_count());
    println!("maps:           {}", maps.len());
    if let (Some(first), Some(last)) = (maps.first(), maps.last()) {
        println!("first map:      {first}");
        println!("last map:       {last}");
    }
    Ok(())
}

fn command_map(args: &[String]) -> Result<(), String> {
    let map = load_map(args)?;
    let classes: BTreeMap<&str, usize> = map
        .entities()
        .iter()
        .map(|entity| entity.classname())
        .fold(BTreeMap::new(), |mut counts, class| {
            *counts.entry(class).or_insert(0) += 1;
            counts
        });
    let spawns = map.spawns();

    println!("map:            {}", map.name());
    println!("file:           {}", map.source().display());
    println!("entities:       {}", map.entities().len());
    println!("spawns:         {}", spawns.len());
    for spawn in &spawns {
        println!("spawn origin:   {:?}", spawn.origin());
    }
    println!("brush models:   {}", map.brush_models());
    println!("brush entities: {}", map.brush_entities());
    println!("textures:       {}", map.textures());
    println!("top classes:");
    let mut listed: Vec<(&str, usize)> = classes.into_iter().collect();
    listed.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(right.0)));
    for (class, count) in listed.into_iter().take(8) {
        println!("  {count:5}  {class}");
    }
    Ok(())
}

fn command_trace(args: &[String]) -> Result<(), String> {
    let map = load_map(args)?;
    let start = vector(args, "--from")?;
    let end = vector(args, "--to")?;
    let mut collision = map.collision().clone();
    collision.set_use_hull(if args.iter().any(|arg| arg == "--duck") {
        1
    } else {
        0
    });

    let trace = collision.player_trace(start, end, 0, -1);
    println!("from:           {start:?}");
    println!("to:             {end:?}");
    println!(
        "hull:           {}",
        if collision.use_hull() == 1 {
            "duck"
        } else {
            "stand"
        }
    );
    println!("fraction:       {:.6}", trace.fraction);
    println!("end position:   {:?}", trace.end_pos);
    println!("plane normal:   {:?}", trace.plane_normal);
    println!("entity:         {}", trace.ent);
    println!("start solid:    {}", trace.start_solid);
    println!("all solid:      {}", trace.all_solid);
    Ok(())
}

fn command_simulate(args: &[String]) -> Result<(), String> {
    let assets = flag(args, "--assets").ok_or("--assets DIR is required")?;
    let game_dir = flag(args, "--game").unwrap_or("valve");
    let name = flag(args, "--map").ok_or("--map NAME is required")?;
    let mut session =
        hl_game::Session::start(hl_engine::Config::with_game_dir(assets, game_dir), name)
            .map_err(|error| error.to_string())?;

    let ticks: usize = number("--ticks", flag(args, "--ticks").or(Some("200")))?;
    let forward: f32 = number("--forward", flag(args, "--forward").or(Some("320")))?;
    let bhop = args.iter().any(|arg| arg == "--bhop");
    let csv = args.iter().any(|arg| arg == "--csv");
    if let Some(yaw) = flag(args, "--yaw") {
        let yaw: f32 = number("--yaw", Some(yaw))?;
        session.game_mut().player_mut().state.angles = Vec3::new(0.0, yaw, 0.0);
    }

    let start = session.game().player_origin();
    if csv {
        println!("tick,ox,oy,oz,vx,vy,vz,onground,touched");
    }

    let msec = 50;
    let reports = session.run(ticks, |session| {
        let game = session.game();
        let mut buttons = 0;
        if game.player().state.on_ground != -1 && (bhop || game.tick() == 10) {
            buttons |= IN_JUMP;
        }
        game.player().command(msec, forward, 0.0, 0.0, buttons)
    });

    for report in &reports {
        if csv {
            let touched = report
                .touched
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(";");
            println!(
                "{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{}",
                report.tick,
                report.origin.x,
                report.origin.y,
                report.origin.z,
                report.velocity.x,
                report.velocity.y,
                report.velocity.z,
                report.on_ground,
                touched
            );
        }
    }

    let Some(last) = reports.last() else {
        return Err("no ticks ran".into());
    };
    let distance = (last.origin - start).length();
    println!("map:            {}", session.map_name());
    println!("ticks:          {} of {msec} ms", reports.len());
    println!("start:          {start:?}");
    println!("end:            {:?}", last.origin);
    println!("distance:       {distance:.3}");
    println!("velocity:       {:?}", last.velocity);
    println!("onground:       {}", last.on_ground);
    println!("entities:       {}", session.game().entities().len());
    println!("player hull:    {PLAYER_HULL_MINS:?} .. {PLAYER_HULL_MAXS:?}");
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("info") => command_info(&args[1..]),
        Some("map") => command_map(&args[1..]),
        Some("trace") => command_trace(&args[1..]),
        Some("simulate") => command_simulate(&args[1..]),
        Some("-h" | "--help" | "help") | None => {
            println!("{}", usage());
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other}\n\n{}", usage())),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("hl-rs: {message}");
            ExitCode::from(2)
        }
    }
}
