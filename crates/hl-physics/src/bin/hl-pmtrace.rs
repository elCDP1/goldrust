//! Deterministic player-physics trace tool (`traces/FORMAT.md`, v1).
//!
//! ```text
//! hl-pmtrace run     --assets DIR --scenario FILE --out FILE [--source goldrust]
//! hl-pmtrace compare --reference FILE --actual FILE [--tol 0.01]
//! ```
//!
//! `run` plays a scenario from `parity/escenarios/` on a real map with the
//! Rust step and writes a CSV trace. `compare` diffs an oracle trace against
//! a Rust trace with the tolerance rules of the format.
//!
//! The tool is a thin driver: all movement comes from `hl-physics`, so a
//! divergence in this output is a divergence in the physics, not in the tool.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use hl_formats::bsp::Bsp;
use hl_math::Vec3;
use hl_physics::collision::CollisionWorld;
use hl_physics::state::{IN_DUCK, IN_JUMP, IN_USE, MOVETYPE_WALK, PlayerState};
use hl_physics::{MoveParams, Usercmd, player_move};

/// Bits of the input actions a scenario can name.
#[derive(Clone, Copy, Debug)]
struct Actions {
    buttons: i32,
    forward: f32,
    side: f32,
}

impl Actions {
    fn nothing() -> Self {
        Self {
            buttons: 0,
            forward: 0.0,
            side: 0.0,
        }
    }
}

/// One `input` line of a scenario.
#[derive(Clone, Copy, Debug)]
struct InputPhase {
    first: usize,
    last: usize,
    actions: Actions,
}

/// A parsed scenario.
struct Scenario {
    name: String,
    map: String,
    msec: i32,
    ticks: usize,
    spawn: Option<Vec3>,
    spawn_z: f32,
    phases: Vec<InputPhase>,
    /// When set, press jump on every tick where the player is on the ground.
    bhop_until: Option<usize>,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    let result = match command.as_str() {
        "run" => command_run(&args[1..]),
        "compare" => command_compare(&args[1..]),
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n{USAGE}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("hl-pmtrace: {message}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "\
usage:
  hl-pmtrace run     --assets DIR --scenario FILE --out FILE [--source goldrust]
  hl-pmtrace compare --reference FILE --actual FILE [--tol 0.01]";

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

fn command_run(args: &[String]) -> Result<(), String> {
    let assets = flag(args, "--assets").ok_or("run needs --assets DIR")?;
    let scenario_path = flag(args, "--scenario").ok_or("run needs --scenario FILE")?;
    let source = flag(args, "--source").unwrap_or("goldrust");

    let scenario_text = std::fs::read_to_string(scenario_path)
        .map_err(|error| format!("{scenario_path}: {error}"))?;
    let scenario_name = Path::new(scenario_path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "trace".to_string());
    let scenario = parse_scenario(&scenario_name, &scenario_text)?;

    let out = flag(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("traces/goldrust/{scenario_name}.csv")));

    let map_path = Path::new(assets)
        .join("valve/maps")
        .join(format!("{}.bsp", scenario.map));
    let data =
        std::fs::read(&map_path).map_err(|error| format!("{}: {error}", map_path.display()))?;
    let bsp = Bsp::parse(data).map_err(|error| format!("{}: {error}", map_path.display()))?;

    let spawn = match scenario.spawn {
        Some(origin) => origin,
        None => spawn_point(&bsp).ok_or_else(|| {
            format!(
                "{} has no info_player_start; the scenario needs a spawn line",
                map_path.display()
            )
        })?,
    };

    let mut world =
        CollisionWorld::from_bsp(&bsp).map_err(|error| format!("collision world: {error}"))?;
    let mut state = PlayerState {
        origin: spawn + Vec3::new(0.0, 0.0, 1.0 + scenario.spawn_z),
        velocity: Vec3::ZERO,
        view_offset: Vec3::new(0.0, 0.0, 28.0),
        on_ground: -1,
        movetype: MOVETYPE_WALK,
        friction: 1.0,
        ..PlayerState::default()
    };

    let params = MoveParams {
        max_speed: 320.0,
        ..MoveParams::default()
    };

    let mut csv = String::new();
    let _ = writeln!(csv, "# hl-pmtrace v1");
    let _ = writeln!(csv, "# map={}", scenario.map);
    let _ = writeln!(csv, "# scenario={}", scenario.name);
    let _ = writeln!(csv, "# msec={}", scenario.msec);
    let _ = writeln!(csv, "# source={source}");
    let _ = writeln!(
        csv,
        "tick,ox,oy,oz,vx,vy,vz,px,py,pz,buttons,onground,waterlevel,ducking,movetype,onladder,touched,checksum"
    );

    for tick in 0..scenario.ticks {
        let mut actions = Actions::nothing();
        for phase in &scenario.phases {
            if tick >= phase.first && tick <= phase.last {
                actions = phase.actions;
            }
        }

        if scenario
            .bhop_until
            .is_some_and(|until| tick <= until && state.on_ground != -1)
        {
            actions.buttons |= IN_JUMP;
        }

        let mut cmd = Usercmd {
            view_angles: Vec3::ZERO,
            forward_move: actions.forward,
            side_move: actions.side,
            up_move: 0.0,
            buttons: actions.buttons,
            msec: scenario.msec,
        };
        let report = player_move(&params, &mut cmd, &mut state, &mut world);

        let touched: BTreeSet<i32> = state.touched.iter().map(|trace| trace.ent).collect();
        let touched = touched
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(";");

        let checksum = checksum(&state);
        let _ = writeln!(
            csv,
            "{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{},{},0x{:08x}",
            tick,
            state.origin.x,
            state.origin.y,
            state.origin.z,
            state.velocity.x,
            state.velocity.y,
            state.velocity.z,
            state.angles.x,
            state.angles.y,
            state.angles.z,
            cmd.buttons,
            state.on_ground,
            state.water_level,
            i32::from(report.ducking),
            state.movetype,
            i32::from(report.on_ladder),
            touched,
            checksum,
        );
    }

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(&out, csv).map_err(|error| format!("{}: {error}", out.display()))?;
    println!("wrote {}", out.display());
    Ok(())
}

fn checksum(state: &PlayerState) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for value in [
        state.origin.x,
        state.origin.y,
        state.origin.z,
        state.velocity.x,
        state.velocity.y,
        state.velocity.z,
    ] {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    hash
}

fn spawn_point(bsp: &Bsp) -> Option<Vec3> {
    let text = bsp.entities();
    for block in text.split('{').skip(1) {
        let block = block.split('}').next().unwrap_or("");
        let values: Vec<&str> = block.split('"').skip(1).step_by(2).map(str::trim).collect();
        let mut is_spawn = false;
        let mut origin = None;
        for pair in values.chunks_exact(2) {
            match pair[0] {
                "classname" => is_spawn = pair[1] == "info_player_start",
                "origin" => {
                    let mut parts = pair[1].split_whitespace();
                    origin = Some(Vec3::new(
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                    ));
                }
                _ => {}
            }
        }
        if is_spawn {
            return origin;
        }
    }
    None
}

fn parse_scenario(default_name: &str, text: &str) -> Result<Scenario, String> {
    let mut scenario = Scenario {
        name: default_name.to_string(),
        map: String::new(),
        msec: 100,
        ticks: 0,
        spawn: None,
        spawn_z: 0.0,
        phases: Vec::new(),
        bhop_until: None,
    };

    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        let error = |message: String| format!("line {}: {message}", number + 1);

        match key {
            "map" => {
                scenario.map = rest
                    .first()
                    .ok_or_else(|| error("map needs a name".into()))?
                    .to_string();
            }
            "msec" => {
                scenario.msec = rest
                    .first()
                    .ok_or_else(|| error("msec needs a value".into()))?
                    .parse()
                    .map_err(|_| error("bad msec".into()))?;
            }
            "ticks" => {
                scenario.ticks = rest
                    .first()
                    .ok_or_else(|| error("ticks needs a value".into()))?
                    .parse()
                    .map_err(|_| error("bad ticks".into()))?;
            }
            "spawn" => {
                if rest.len() == 3 {
                    let x = rest[0].parse().map_err(|_| error("bad spawn x".into()))?;
                    let y = rest[1].parse().map_err(|_| error("bad spawn y".into()))?;
                    let z = rest[2].parse().map_err(|_| error("bad spawn z".into()))?;
                    scenario.spawn = Some(Vec3::new(x, y, z));
                } else if rest.as_slice() != ["auto"] {
                    return Err(error("spawn is `auto` or three numbers".into()));
                }
            }
            "spawn_z" => {
                scenario.spawn_z = rest
                    .first()
                    .ok_or_else(|| error("spawn_z needs a value".into()))?
                    .parse()
                    .map_err(|_| error("bad spawn_z".into()))?;
            }
            "input" => {
                if rest.len() < 3 {
                    return Err(error("input needs `first last action...`".into()));
                }
                let first: usize = rest[0]
                    .parse()
                    .map_err(|_| error("bad first tick".into()))?;
                let last: usize = rest[1].parse().map_err(|_| error("bad last tick".into()))?;
                let mut actions = Actions::nothing();
                let mut speed = 320.0f32;
                for token in &rest[2..] {
                    match *token {
                        "nothing" => {}
                        "jump" => actions.buttons |= IN_JUMP,
                        "duck" => actions.buttons |= IN_DUCK,
                        "use" => actions.buttons |= IN_USE,
                        "forward" => actions.forward = 320.0,
                        "back" => actions.forward = -320.0,
                        "moveright" => actions.side = 320.0,
                        "moveleft" => actions.side = -320.0,
                        "jump_button" => actions.buttons |= IN_JUMP,
                        other => {
                            speed = other
                                .parse()
                                .map_err(|_| error(format!("unknown action {other}")))?;
                        }
                    }
                }
                if actions.forward != 0.0 {
                    actions.forward = actions.forward.signum() * speed;
                }
                if actions.side != 0.0 {
                    actions.side = actions.side.signum() * speed;
                }
                scenario.phases.push(InputPhase {
                    first,
                    last,
                    actions,
                });
            }
            "bhop" => {
                scenario.bhop_until = Some(
                    rest.first()
                        .ok_or_else(|| error("bhop needs a last tick".into()))?
                        .parse()
                        .map_err(|_| error("bad bhop tick".into()))?,
                );
            }
            other => return Err(error(format!("unknown key {other}"))),
        }
    }

    if scenario.map.is_empty() {
        return Err("scenario has no map".into());
    }
    if scenario.ticks == 0 {
        return Err("scenario has no ticks".into());
    }
    Ok(scenario)
}

fn command_compare(args: &[String]) -> Result<(), String> {
    let reference = flag(args, "--reference").ok_or("compare needs --reference FILE")?;
    let actual = flag(args, "--actual").ok_or("compare needs --actual FILE")?;
    let tolerance: f64 = flag(args, "--tol")
        .unwrap_or("0.01")
        .parse()
        .map_err(|_| "bad --tol".to_string())?;

    let reference = read_trace(reference)?;
    let actual = read_trace(actual)?;

    if reference.meta.get("map") != actual.meta.get("map") {
        return Err(format!(
            "map mismatch: reference {:?}, actual {:?}",
            reference.meta.get("map"),
            actual.meta.get("map")
        ));
    }
    if reference.meta.get("msec") != actual.meta.get("msec") {
        return Err("msec mismatch".into());
    }
    if reference.rows.len() != actual.rows.len() {
        return Err(format!(
            "tick count mismatch: reference {}, actual {}",
            reference.rows.len(),
            actual.rows.len()
        ));
    }

    let mut different = 0usize;
    for (index, (left, right)) in reference.rows.iter().zip(&actual.rows).enumerate() {
        if left.len() != right.len() {
            return Err(format!("row {index}: column count mismatch"));
        }
        for ((column, left), right) in reference.header.iter().zip(left.iter()).zip(right.iter()) {
            let same = if let (Ok(a), Ok(b)) = (left.parse::<f64>(), right.parse::<f64>()) {
                if column.is_empty() {
                    true
                } else if is_integer_column(column) {
                    left == right
                } else {
                    (a - b).abs() <= tolerance
                }
            } else {
                left == right
            };
            if !same {
                different += 1;
                if different <= 20 {
                    println!("tick {index} column {column}: reference {left} actual {right}");
                }
            }
        }
    }

    if different > 0 {
        return Err(format!("{different} field differences outside tolerance"));
    }
    println!(
        "identical: {} ticks, tolerance {tolerance}",
        reference.rows.len()
    );
    Ok(())
}

fn is_integer_column(name: &str) -> bool {
    matches!(
        name,
        "tick"
            | "buttons"
            | "onground"
            | "waterlevel"
            | "ducking"
            | "movetype"
            | "onladder"
            | "checksum"
    )
}

struct Trace {
    meta: std::collections::BTreeMap<String, String>,
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn read_trace(path: &str) -> Result<Trace, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut meta = std::collections::BTreeMap::new();
    let mut header = Vec::new();
    let mut rows = Vec::new();

    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            let rest = rest.trim();
            if let Some((key, value)) = rest.split_once('=') {
                meta.insert(key.trim().to_string(), value.trim().to_string());
            }
            continue;
        }
        let fields: Vec<String> = line
            .split(',')
            .map(|field| field.trim().to_string())
            .collect();
        if header.is_empty() {
            header = fields;
            continue;
        }
        if fields.len() != header.len() {
            return Err(format!(
                "{path}: line {} has wrong column count",
                number + 1
            ));
        }
        rows.push(fields);
    }

    if header.is_empty() {
        return Err(format!("{path}: no header line"));
    }
    if meta.get("hl-pmtrace").map(String::as_str) != Some("v1") {
        return Err(format!("{path}: not a v1 trace"));
    }

    Ok(Trace { meta, header, rows })
}
