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
use hl_physics::{MoveParams, MoveVars, Usercmd, player_move};

/// Bits of the input actions a scenario can name.
///
/// Each control records whether the phase names it, so a later phase can
/// override one control (for example `jump`) and leave the others (for
/// example `forward`) running. See `Scenario::commands`.
#[derive(Clone, Copy, Debug, Default)]
struct Actions {
    buttons: i32,
    buttons_set: bool,
    forward: f32,
    forward_set: bool,
    side: f32,
    side_set: bool,
}

impl Actions {
    fn nothing() -> Self {
        Self::default()
    }
}

/// One command of the scripted input, independent of who executes it.
#[derive(Clone, Copy, Debug)]
struct TickCommand {
    msec: i32,
    buttons: i32,
    forward: f32,
    side: f32,
    up: f32,
    /// Press jump on every tick where the player is on the ground.
    autojump: bool,
}

/// One `input` line of a scenario.
#[derive(Clone, Copy, Debug)]
struct InputPhase {
    first: usize,
    last: usize,
    actions: Actions,
}

/// A parsed scenario.
#[derive(Debug)]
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

impl Scenario {
    /// Expand the scenario into one command per tick.
    ///
    /// Phases layer in file order. A later phase replaces only the controls
    /// it names: `input 20 39 jump` while `input 0 59 forward 320` runs keeps
    /// the forward movement and adds jump. A phase that names no control
    /// (`nothing`) clears the controls it names, which is none, so it only
    /// stops earlier phases that have already ended.
    fn commands(&self) -> Vec<TickCommand> {
        let mut out = Vec::with_capacity(self.ticks);
        for tick in 0..self.ticks {
            let mut buttons = 0;
            let mut forward = 0.0;
            let mut side = 0.0;
            for phase in &self.phases {
                if tick < phase.first || tick > phase.last {
                    continue;
                }
                if phase.actions.buttons_set {
                    buttons = phase.actions.buttons;
                }
                if phase.actions.forward_set {
                    forward = phase.actions.forward;
                }
                if phase.actions.side_set {
                    side = phase.actions.side;
                }
            }
            out.push(TickCommand {
                msec: self.msec,
                buttons,
                forward,
                side,
                up: 0.0,
                autojump: self.bhop_until.is_some_and(|until| tick <= until),
            });
        }
        out
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    let result = match command.as_str() {
        "run" => command_run(&args[1..]),
        "script" => command_script(&args[1..]),
        "import" => command_import(&args[1..]),
        "replay" => command_replay(&args[1..]),
        "compare" => command_compare(&args[1..]),
        "verify-input" => command_verify_input(&args[1..]),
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
  hl-pmtrace script  --scenario FILE --out FILE
  hl-pmtrace import  --oracle FILE --out FILE
  hl-pmtrace replay  --assets DIR --oracle FILE --out FILE
  hl-pmtrace compare --reference FILE --actual FILE [--tol 0.01]
  hl-pmtrace verify-input --script FILE --oracle FILE";

/// The command script read by the instrumented server (`GOLDRUST_ORACLE_SCRIPT`).
///
/// One row per server tick. The server overwrites the usercmd of every
/// authoritative move with the next row, so the script is the only input
/// source during a capture. `autojump` asks the server to press jump while the
/// player is on the ground, which is how bunny hop input stays in sync with
/// the real server state.
fn command_script(args: &[String]) -> Result<(), String> {
    let scenario_path = flag(args, "--scenario").ok_or("script needs --scenario FILE")?;
    let text = std::fs::read_to_string(scenario_path)
        .map_err(|error| format!("{scenario_path}: {error}"))?;
    let name = Path::new(scenario_path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "script".to_string());
    let scenario = parse_scenario(&name, &text)?;
    let out = flag(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("traces/scripts/{name}.oracle.csv")));

    let mut csv = String::new();
    let _ = writeln!(csv, "# goldrust-script v1");
    let _ = writeln!(csv, "# map={}", scenario.map);
    let _ = writeln!(csv, "# scenario={}", scenario.name);
    let _ = writeln!(csv, "# ticks={}", scenario.ticks);
    let _ = writeln!(csv, "# spawn_z={}", scenario.spawn_z);
    let _ = writeln!(csv, "msec,buttons,forward,side,up,autojump");
    for command in scenario.commands() {
        let _ = writeln!(
            csv,
            "{},{},{:.1},{:.1},{:.1},{}",
            command.msec,
            command.buttons,
            command.forward,
            command.side,
            command.up,
            i32::from(command.autojump),
        );
    }

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(&out, csv).map_err(|error| format!("{}: {error}", out.display()))?;
    println!(
        "wrote {} ({} ticks, map {})",
        out.display(),
        scenario.ticks,
        scenario.map
    );
    Ok(())
}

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

    for (tick, command) in scenario.commands().into_iter().enumerate() {
        let mut buttons = command.buttons;
        if command.autojump && state.on_ground != -1 {
            buttons |= IN_JUMP;
        }

        let mut cmd = Usercmd {
            view_angles: Vec3::ZERO,
            forward_move: command.forward,
            side_move: command.side,
            up_move: command.up,
            buttons,
            msec: command.msec,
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

/// One row of a `goldrust-script v1` command script.
struct ScriptRow {
    msec: i32,
    buttons: i32,
    forward: f32,
    side: f32,
    up: f32,
    autojump: bool,
}

fn read_script(path: &str) -> Result<Vec<ScriptRow>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut rows = Vec::new();
    let mut seen_header = false;

    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !seen_header {
            seen_header = true;
            if !line.starts_with("msec,") {
                return Err(format!("{path}: not a goldrust-script v1 header"));
            }
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        let error = |what: &str| format!("{path}: line {}: bad {what}", number + 1);
        if fields.len() != 6 {
            return Err(format!("{path}: line {}: bad column count", number + 1));
        }
        rows.push(ScriptRow {
            msec: fields[0].parse().map_err(|_| error("msec"))?,
            buttons: fields[1].parse().map_err(|_| error("buttons"))?,
            forward: fields[2].parse().map_err(|_| error("forward"))?,
            side: fields[3].parse().map_err(|_| error("side"))?,
            up: fields[4].parse().map_err(|_| error("up"))?,
            autojump: fields[5] != "0",
        });
    }

    if rows.is_empty() {
        return Err(format!("{path}: no commands"));
    }
    Ok(rows)
}

/// Prove that the reference server consumed every scripted command.
///
/// The raw capture records the usercmd of each authoritative move, so this
/// compares the cmd the server received with the cmd the script asked for.
/// A row count mismatch or a different value is an error: the capture is not
/// usable, even if the trace looks reasonable.
fn command_verify_input(args: &[String]) -> Result<(), String> {
    let script = flag(args, "--script").ok_or("verify-input needs --script FILE")?;
    let oracle = flag(args, "--oracle").ok_or("verify-input needs --oracle FILE")?;

    let script = read_script(script)?;
    let capture = read_oracle(oracle)?;

    if capture.rows.len() < script.len() {
        return Err(format!(
            "{} commands asked, {} executed: the script was not fully consumed",
            script.len(),
            capture.rows.len()
        ));
    }

    // After the last command the injector sends zero-length commands, which
    // PM_Move still records. The tail must be exactly that: no movement.
    for (index, row) in capture.rows.iter().enumerate().skip(script.len()) {
        if row.msec != 0 || row.forward != 0.0 || row.side != 0.0 {
            return Err(format!(
                "tick {index}: the script ended after {} commands but the server still ran input",
                script.len()
            ));
        }
    }

    let mut autojumps = 0usize;
    for (index, (asked, got)) in script
        .iter()
        .zip(capture.rows.iter().take(script.len()))
        .enumerate()
    {
        let at = |what: &str| format!("command {index}: {what} asked/got");
        if asked.msec != got.msec {
            return Err(format!("{} {} {}", at("msec"), asked.msec, got.msec));
        }
        for (name, asked, got) in [
            ("forward", asked.forward, got.forward),
            ("side", asked.side, got.side),
            ("up", asked.up, got.up),
        ] {
            if (asked - got).abs() > 1e-3 {
                return Err(format!("{name} {} {asked} {got}", at(name)));
            }
        }
        if asked.autojump {
            if got.buttons & IN_JUMP != 0 {
                autojumps += 1;
            }
        } else if asked.buttons != got.buttons {
            return Err(format!(
                "{} {} {}",
                at("buttons"),
                asked.buttons,
                got.buttons
            ));
        }
    }

    println!(
        "verified {} commands (msec, buttons, movement axes); autojump pressed on {} of them",
        script.len(),
        autojumps
    );
    Ok(())
}

fn checksum(state: &PlayerState) -> u32 {
    checksum_values(state.origin, state.velocity)
}

fn checksum_values(origin: Vec3, velocity: Vec3) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for value in [
        origin.x, origin.y, origin.z, velocity.x, velocity.y, velocity.z,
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
                        "jump" | "jump_button" => {
                            actions.buttons |= IN_JUMP;
                            actions.buttons_set = true;
                        }
                        "duck" => {
                            actions.buttons |= IN_DUCK;
                            actions.buttons_set = true;
                        }
                        "use" => {
                            actions.buttons |= IN_USE;
                            actions.buttons_set = true;
                        }
                        "forward" => {
                            actions.forward = 320.0;
                            actions.forward_set = true;
                        }
                        "back" => {
                            actions.forward = -320.0;
                            actions.forward_set = true;
                        }
                        "moveright" => {
                            actions.side = 320.0;
                            actions.side_set = true;
                        }
                        "moveleft" => {
                            actions.side = -320.0;
                            actions.side_set = true;
                        }
                        other => {
                            speed = other
                                .parse()
                                .map_err(|_| error(format!("unknown action {other}")))?;
                        }
                    }
                }
                if actions.forward_set {
                    actions.forward = actions.forward.signum() * speed;
                }
                if actions.side_set {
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
    let mut checksum_differences = 0usize;
    let mut max_delta: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
    for (index, (left, right)) in reference.rows.iter().zip(&actual.rows).enumerate() {
        if left.len() != right.len() {
            return Err(format!("row {index}: column count mismatch"));
        }
        for ((column, left), right) in reference.header.iter().zip(left.iter()).zip(right.iter()) {
            let same = if column == "checksum" {
                // Derived field: a bit difference is reported below, not
                // treated as a tolerance failure.
                true
            } else if let (Ok(a), Ok(b)) = (left.parse::<f64>(), right.parse::<f64>()) {
                if column.is_empty() {
                    true
                } else if is_integer_column(column) {
                    left == right
                } else {
                    let delta = (a - b).abs();
                    let entry = max_delta.entry(column.as_str()).or_insert(0.0);
                    if delta > *entry {
                        *entry = delta;
                    }
                    delta <= tolerance
                }
            } else {
                left == right
            };
            if column == "checksum" && left != right {
                checksum_differences += 1;
            }
            if !same {
                different += 1;
                if different <= 20 {
                    println!("tick {index} column {column}: reference {left} actual {right}");
                }
            }
        }
    }

    let deviations: Vec<String> = max_delta
        .iter()
        .filter(|(_, delta)| **delta > 0.0)
        .map(|(column, delta)| format!("{column} {delta:.6}"))
        .collect();
    if !deviations.is_empty() {
        println!(
            "max float deviation: {} (tolerance {tolerance})",
            deviations.join(", ")
        );
    }
    if checksum_differences > 0 {
        println!(
            "bitwise drift: {checksum_differences}/{} ticks have a different checksum",
            reference.rows.len()
        );
    }

    if different > 0 {
        return Err(format!("{different} field differences outside tolerance"));
    }
    println!(
        "identical within tolerance: {} ticks, tolerance {tolerance}",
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
            match rest.split_once('=') {
                Some((key, value)) => {
                    meta.insert(key.trim().to_string(), value.trim().to_string());
                }
                None => {
                    meta.insert(rest.to_string(), String::new());
                }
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
    if !meta.contains_key("hl-pmtrace v1")
        && meta.get("hl-pmtrace").map(String::as_str) != Some("v1")
    {
        return Err(format!("{path}: not a v1 trace"));
    }

    Ok(Trace { meta, header, rows })
}

/// One tick of a `goldrust-oracle v1` capture (`traces/raw/*.oracle.csv`).
struct OracleRow {
    tick: u64,
    msec: i32,
    buttons: i32,
    forward: f32,
    side: f32,
    up: f32,
    cmd_angles: Vec3,
    origin: Vec3,
    velocity: Vec3,
    angles: Vec3,
    on_ground: i32,
    water_level: i32,
    ducking: i32,
    movetype: i32,
    on_ladder: i32,
    touched: String,
}

struct OracleCapture {
    meta: std::collections::BTreeMap<String, String>,
    rows: Vec<OracleRow>,
}

fn read_oracle(path: &str) -> Result<OracleCapture, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut meta = std::collections::BTreeMap::new();
    let mut rows = Vec::new();
    let mut seen_header = false;

    for (number, line) in text.lines().enumerate() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            let rest = rest.trim();
            match rest.split_once('=') {
                Some((key, value)) => {
                    meta.insert(key.trim().to_string(), value.trim().to_string());
                }
                None => {
                    meta.insert(rest.to_string(), String::new());
                }
            }
            continue;
        }
        if !seen_header {
            seen_header = true;
            if !line.starts_with("tick,msec,buttons") {
                return Err(format!("{path}: not a goldrust-oracle v1 header"));
            }
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        let error = |what: &str| format!("{path}: line {}: bad {what}", number + 1);
        if fields.len() != 24 {
            return Err(format!(
                "{path}: line {}: {} columns",
                number + 1,
                fields.len()
            ));
        }
        let float = |index: usize| -> Result<f32, String> {
            fields[index]
                .parse()
                .map_err(|_| error(&format!("column {index}")))
        };
        let int = |index: usize| -> Result<i32, String> {
            fields[index]
                .parse()
                .map_err(|_| error(&format!("column {index}")))
        };
        rows.push(OracleRow {
            tick: fields[0].parse().map_err(|_| error("tick"))?,
            msec: int(1)?,
            buttons: int(2)?,
            forward: float(3)?,
            side: float(4)?,
            up: float(5)?,
            cmd_angles: Vec3::new(float(6)?, float(7)?, float(8)?),
            origin: Vec3::new(float(9)?, float(10)?, float(11)?),
            velocity: Vec3::new(float(12)?, float(13)?, float(14)?),
            angles: Vec3::new(float(15)?, float(16)?, float(17)?),
            on_ground: int(18)?,
            water_level: int(19)?,
            ducking: int(20)?,
            movetype: int(21)?,
            on_ladder: int(22)?,
            touched: fields.get(23).copied().unwrap_or("").to_string(),
        });
    }

    if !meta.contains_key("goldrust-oracle v1") && !meta.contains_key("goldrust-oracle") {
        return Err(format!("{path}: not a goldrust-oracle v1 capture"));
    }
    if rows.is_empty() {
        return Err(format!("{path}: no rows"));
    }
    Ok(OracleCapture { meta, rows })
}

fn oracle_vec3(
    meta: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Result<Vec3, String> {
    let value = meta
        .get(key)
        .ok_or_else(|| format!("oracle capture has no {key}"))?;
    let mut parts = value.split_whitespace();
    let mut next = |name: &str| -> Result<f32, String> {
        parts
            .next()
            .ok_or_else(|| format!("oracle {key} has no {name}"))?
            .parse()
            .map_err(|_| format!("oracle {key} has a bad {name}"))
    };
    Ok(Vec3::new(next("x")?, next("y")?, next("z")?))
}

fn oracle_f32(meta: &std::collections::BTreeMap<String, String>, key: &str) -> Result<f32, String> {
    meta.get(key)
        .ok_or_else(|| format!("oracle capture has no {key}"))?
        .parse()
        .map_err(|_| format!("oracle {key} is not a number"))
}

fn oracle_i32(meta: &std::collections::BTreeMap<String, String>, key: &str) -> Result<i32, String> {
    oracle_f32(meta, key).map(|value| value as i32)
}

fn trace_header(map: &str, scenario: &str, msec: &str, source: &str) -> String {
    let mut csv = String::new();
    let _ = writeln!(csv, "# hl-pmtrace v1");
    let _ = writeln!(csv, "# map={map}");
    let _ = writeln!(csv, "# scenario={scenario}");
    let _ = writeln!(csv, "# msec={msec}");
    let _ = writeln!(csv, "# source={source}");
    let _ = writeln!(
        csv,
        "tick,ox,oy,oz,vx,vy,vz,px,py,pz,buttons,onground,waterlevel,ducking,movetype,onladder,touched,checksum"
    );
    csv
}

/// Write one v1 row. The parameter list is the column list of the format.
#[allow(clippy::too_many_arguments)]
fn trace_row(
    csv: &mut String,
    tick: u64,
    origin: Vec3,
    velocity: Vec3,
    angles: Vec3,
    buttons: i32,
    on_ground: i32,
    water_level: i32,
    ducking: i32,
    movetype: i32,
    on_ladder: i32,
    touched: &str,
) {
    let _ = writeln!(
        csv,
        "{tick},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{},{},0x{:08x}",
        origin.x,
        origin.y,
        origin.z,
        velocity.x,
        velocity.y,
        velocity.z,
        angles.x,
        angles.y,
        angles.z,
        buttons,
        on_ground,
        water_level,
        ducking,
        movetype,
        on_ladder,
        touched,
        checksum_values(origin, velocity),
    );
}

fn write_out(out: &str, text: String) -> Result<(), String> {
    let path = Path::new(out);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("{out}: {error}"))?;
    println!("wrote {out}");
    Ok(())
}

fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "trace".to_string())
}

/// Reformat an oracle capture as a v1 reference trace.
fn command_import(args: &[String]) -> Result<(), String> {
    let oracle = flag(args, "--oracle").ok_or("import needs --oracle FILE")?;
    let out = flag(args, "--out").ok_or("import needs --out FILE")?;
    let capture = read_oracle(oracle)?;

    let map = capture.meta.get("map").cloned().unwrap_or_default();
    let msec = capture.meta.get("msec").cloned().unwrap_or_default();
    let scenario = file_stem(oracle);
    let mut csv = trace_header(&map, &scenario, &msec, "reference");
    for row in &capture.rows {
        trace_row(
            &mut csv,
            row.tick,
            row.origin,
            row.velocity,
            row.angles,
            row.buttons,
            row.on_ground,
            row.water_level,
            row.ducking,
            row.movetype,
            row.on_ladder,
            &row.touched,
        );
    }
    write_out(out, csv)
}

/// Replay the oracle's usercmd stream through the Rust step and write the trace.
fn command_replay(args: &[String]) -> Result<(), String> {
    let assets = flag(args, "--assets").ok_or("replay needs --assets DIR")?;
    let oracle = flag(args, "--oracle").ok_or("replay needs --oracle FILE")?;
    let out = flag(args, "--out").ok_or("replay needs --out FILE")?;
    let capture = read_oracle(oracle)?;
    let meta = &capture.meta;

    let map = meta.get("map").cloned().unwrap_or_default();
    let map_path = Path::new(assets)
        .join("valve/maps")
        .join(format!("{map}.bsp"));
    let data =
        std::fs::read(&map_path).map_err(|error| format!("{}: {error}", map_path.display()))?;
    let bsp = Bsp::parse(data).map_err(|error| format!("{}: {error}", map_path.display()))?;
    let mut world =
        CollisionWorld::from_bsp(&bsp).map_err(|error| format!("collision world: {error}"))?;

    let mut state = PlayerState {
        origin: oracle_vec3(meta, "start_origin")?,
        velocity: oracle_vec3(meta, "start_velocity")?,
        angles: oracle_vec3(meta, "start_angles")?,
        base_velocity: oracle_vec3(meta, "start_basevelocity")?,
        view_offset: oracle_vec3(meta, "start_view_ofs")?,
        punch_angle: oracle_vec3(meta, "start_punchangle").unwrap_or(Vec3::ZERO),
        flags: oracle_i32(meta, "start_flags")?,
        use_hull: oracle_i32(meta, "start_usehull")?.max(0) as usize,
        on_ground: oracle_i32(meta, "start_onground")?,
        water_level: oracle_i32(meta, "start_waterlevel")?,
        water_type: oracle_i32(meta, "start_watertype")?,
        duck_time: oracle_f32(meta, "start_duck_time")?,
        in_duck: oracle_i32(meta, "start_in_duck")? != 0,
        old_buttons: oracle_i32(meta, "start_oldbuttons")?,
        gravity: oracle_f32(meta, "start_gravity")?,
        friction: oracle_f32(meta, "start_friction")?,
        movetype: oracle_i32(meta, "start_movetype")?,
        ..PlayerState::default()
    };

    let params = MoveParams {
        move_vars: MoveVars {
            gravity: oracle_f32(meta, "mv_gravity")?,
            friction: oracle_f32(meta, "mv_friction")?,
            edge_friction: oracle_f32(meta, "mv_edgefriction")?,
            stop_speed: oracle_f32(meta, "mv_stopspeed")?,
            accelerate: oracle_f32(meta, "mv_accelerate")?,
            air_accelerate: oracle_f32(meta, "mv_airaccelerate")?,
            max_velocity: oracle_f32(meta, "mv_maxvelocity")?,
            step_size: oracle_f32(meta, "mv_stepsize")?,
            bounce: oracle_f32(meta, "mv_bounce")?,
            spectator_max_speed: oracle_f32(meta, "mv_spectatormaxspeed")?,
            water_accelerate: oracle_f32(meta, "mv_wateraccelerate")?,
            water_friction: oracle_f32(meta, "mv_waterfriction")?,
            ..MoveVars::default()
        },
        max_speed: oracle_f32(meta, "start_maxspeed")?,
        client_max_speed: oracle_f32(meta, "start_clientmaxspeed")?,
        multiplayer: oracle_i32(meta, "multiplayer")? != 0,
    };

    let msec = meta.get("msec").cloned().unwrap_or_default();
    let scenario = file_stem(oracle);
    let mut csv = trace_header(&map, &scenario, &msec, "goldrust");

    for row in &capture.rows {
        let mut cmd = Usercmd {
            view_angles: row.cmd_angles,
            forward_move: row.forward,
            side_move: row.side,
            up_move: row.up,
            buttons: row.buttons,
            msec: row.msec,
        };
        let report = player_move(&params, &mut cmd, &mut state, &mut world);

        let touched: BTreeSet<i32> = state.touched.iter().map(|trace| trace.ent).collect();
        let touched = touched
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(";");
        trace_row(
            &mut csv,
            row.tick,
            state.origin,
            state.velocity,
            state.angles,
            cmd.buttons,
            state.on_ground,
            state.water_level,
            i32::from(report.ducking),
            state.movetype,
            i32::from(report.on_ladder),
            &touched,
        );
    }

    write_out(out, csv)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Scenario {
        parse_scenario("test", text).expect("scenario parses")
    }

    #[test]
    fn later_phase_overrides_only_the_controls_it_names() {
        // walk_forward.scn: forward for the whole run, jump in the middle.
        let scenario =
            parse("map c1a0\nmsec 50\nticks 60\ninput 0 59 forward 320\ninput 20 39 jump\n");
        let commands = scenario.commands();
        assert_eq!(
            commands[10].forward, 320.0,
            "forward survives the jump phase"
        );
        assert_eq!(commands[10].buttons, 0);
        assert_eq!(commands[30].forward, 320.0);
        assert_eq!(commands[30].buttons, IN_JUMP);
        assert_eq!(commands[40].buttons, 0, "the jump phase ends at 39");
        assert_eq!(commands[40].forward, 320.0);
    }

    #[test]
    fn a_phase_that_ends_stops_its_controls() {
        let scenario = parse("map c1a0\nmsec 50\nticks 20\ninput 0 9 forward 320\n");
        let commands = scenario.commands();
        assert_eq!(commands[9].forward, 320.0);
        assert_eq!(commands[10].forward, 0.0);
    }

    #[test]
    fn named_speed_scales_the_axis() {
        let scenario = parse("map c1a0\nmsec 50\nticks 4\ninput 0 3 back 200\n");
        let commands = scenario.commands();
        assert_eq!(commands[0].forward, -200.0);
        assert_eq!(commands[0].side, 0.0);
    }

    #[test]
    fn bhop_marks_every_tick_up_to_the_limit() {
        let scenario = parse("map c1a0\nmsec 50\nticks 10\ninput 0 9 forward 320\nbhop 5\n");
        let commands = scenario.commands();
        assert!(commands[0].autojump && commands[5].autojump);
        assert!(!commands[6].autojump);
    }

    #[test]
    fn a_phase_can_set_two_axes_and_a_button() {
        let scenario = parse("map c1a0\nmsec 50\nticks 2\ninput 0 1 forward moveright jump\n");
        let commands = scenario.commands();
        assert_eq!(commands[0].forward, 320.0);
        assert_eq!(commands[0].side, 320.0);
        assert_eq!(commands[0].buttons, IN_JUMP);
    }

    #[test]
    fn bad_input_lines_report_the_line_number() {
        let error = parse_scenario("t", "map c1a0\nticks 3\ninput 0 1 sideways\n").unwrap_err();
        assert!(error.contains("line 3"), "{error}");
        assert!(error.contains("sideways"), "{error}");
    }
}
