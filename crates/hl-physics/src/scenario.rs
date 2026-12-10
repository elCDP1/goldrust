//! Parity scenarios and the usercmd scripts derived from them.
//!
//! A scenario (`parity/escenarios/*.scn`) describes one deterministic player
//! simulation: a map, a tick length and a set of input phases. This module
//! parses that format and expands it into a *command script*
//! (`goldrust-script v1`), the per-tick usercmd stream that the oracle build
//! consumes through its opt-in injection hook (`patches/0002-oracle-cmd-injection.patch`).
//!
//! The same scenario therefore drives both sides of a parity run:
//!
//! - the Rust step reads the scenario directly (`hl-pmtrace run`);
//! - the original `PM_Move` receives the expanded script, one command per
//!   authoritative server tick, and records what it actually consumed.
//!
//! [`verify_consumption`] then proves that the commands the original movement
//! code saw are the commands the script asked for.
//!
//! The server splits any command longer than 50 ms into two halves before the
//! game library sees it, so a script for the oracle must use ticks of at most
//! 50 ms. A scenario written for a longer tick is expanded into several
//! shorter ticks that cover the same time span ([`expand`]).

use hl_math::Vec3;

use crate::state::{IN_DUCK, IN_JUMP, IN_USE};

/// Longest command the server runs unsplit, in milliseconds.
pub const MAX_ORACLE_MSEC: i32 = 50;

/// First line of a command script file.
pub const SCRIPT_MAGIC: &str = "# goldrust-script v1";

/// Column header of a command script file.
pub const SCRIPT_HEADER: &str = "tick,msec,buttons,forward,side,up,pitch,yaw,roll,autojump";

/// Bits of the input actions a scenario can name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Actions {
    /// `IN_*` button bits.
    pub buttons: i32,
    /// Forward (positive) or backward (negative) move request.
    pub forward: f32,
    /// Right (positive) or left (negative) move request.
    pub side: f32,
}

impl Actions {
    /// No buttons and no movement.
    pub fn nothing() -> Self {
        Self {
            buttons: 0,
            forward: 0.0,
            side: 0.0,
        }
    }
}

/// One `input` line of a scenario.
#[derive(Clone, Copy, Debug)]
pub struct InputPhase {
    /// First scenario tick the phase covers.
    pub first: usize,
    /// Last scenario tick the phase covers (inclusive).
    pub last: usize,
    /// Actions applied while the phase is active.
    pub actions: Actions,
}

/// A parsed scenario.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Scenario name (file stem).
    pub name: String,
    /// Map the scenario runs on.
    pub map: String,
    /// Scenario tick length in milliseconds.
    pub msec: i32,
    /// Number of scenario ticks.
    pub ticks: usize,
    /// Explicit spawn origin; `None` means `info_player_start`.
    pub spawn: Option<Vec3>,
    /// Extra height above the spawn point.
    pub spawn_z: f32,
    /// View yaw (degrees) sent with every command; the engine copies it into the
    /// player's `v_angle`, so it also sets the walking direction.
    pub yaw: f32,
    /// Input phases; later phases win where they overlap.
    pub phases: Vec<InputPhase>,
    /// When set, press jump on every tick where the player is on the ground.
    pub bhop_until: Option<usize>,
}

impl Scenario {
    /// Actions in force at a scenario tick (the last matching phase wins).
    pub fn actions_at(&self, tick: usize) -> Actions {
        let mut actions = Actions::nothing();
        for phase in &self.phases {
            if tick >= phase.first && tick <= phase.last {
                actions = phase.actions;
            }
        }
        actions
    }
}

/// Parse the text of a scenario file.
pub fn parse_scenario(default_name: &str, text: &str) -> Result<Scenario, String> {
    let mut scenario = Scenario {
        name: default_name.to_string(),
        map: String::new(),
        msec: 100,
        ticks: 0,
        spawn: None,
        spawn_z: 0.0,
        yaw: 0.0,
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
            "yaw" => {
                scenario.yaw = rest
                    .first()
                    .ok_or_else(|| error("yaw needs a value".into()))?
                    .parse()
                    .map_err(|_| error("bad yaw".into()))?;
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
                        "jump" | "jump_button" => actions.buttons |= IN_JUMP,
                        "duck" => actions.buttons |= IN_DUCK,
                        "use" => actions.buttons |= IN_USE,
                        "forward" => actions.forward = 320.0,
                        "back" => actions.forward = -320.0,
                        "moveright" => actions.side = 320.0,
                        "moveleft" => actions.side = -320.0,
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
    if scenario.msec <= 0 {
        return Err("msec must be positive".into());
    }
    Ok(scenario)
}

/// Where the oracle player starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScriptSpawn {
    /// Keep the engine's own spawn and add `dz` to its height (`spawn auto`).
    Auto {
        /// Extra height above the spawn point.
        dz: f32,
    },
    /// Teleport to this exact origin before the first command.
    Origin(Vec3),
}

/// One command of a script: what the oracle must feed to `PM_Move`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptRow {
    /// Command index, from 0.
    pub tick: usize,
    /// Command duration in milliseconds.
    pub msec: i32,
    /// `IN_*` button bits.
    pub buttons: i32,
    /// Forward move request.
    pub forward: f32,
    /// Side move request.
    pub side: f32,
    /// Up move request.
    pub up: f32,
    /// View angles (pitch, yaw, roll).
    pub angles: Vec3,
    /// Add `IN_JUMP` while the player stands on the ground (bunny hop).
    pub autojump: bool,
}

/// A command script (`goldrust-script v1`).
#[derive(Clone, Debug)]
pub struct Script {
    /// Scenario name.
    pub scenario: String,
    /// Map the script is meant for.
    pub map: String,
    /// Start rule.
    pub spawn: ScriptSpawn,
    /// One row per authoritative movement tick.
    pub rows: Vec<ScriptRow>,
}

/// Expand a scenario into oracle commands of `target_msec` milliseconds.
///
/// `scenario.msec` must be a multiple of `target_msec`; each scenario tick
/// becomes `scenario.msec / target_msec` commands that carry the same input,
/// so the simulated time is unchanged. `target_msec` must be in
/// `1..=MAX_ORACLE_MSEC`.
pub fn expand(scenario: &Scenario, target_msec: i32) -> Result<Script, String> {
    if !(1..=MAX_ORACLE_MSEC).contains(&target_msec) {
        return Err(format!(
            "target msec {target_msec} is outside 1..={MAX_ORACLE_MSEC}; the server splits longer commands"
        ));
    }
    if scenario.msec % target_msec != 0 {
        return Err(format!(
            "scenario msec {} is not a multiple of {target_msec}",
            scenario.msec
        ));
    }
    let factor = (scenario.msec / target_msec) as usize;

    let mut rows = Vec::with_capacity(scenario.ticks * factor);
    for tick in 0..scenario.ticks {
        let actions = scenario.actions_at(tick);
        let autojump = scenario.bhop_until.is_some_and(|until| tick <= until);
        for _ in 0..factor {
            rows.push(ScriptRow {
                tick: rows.len(),
                msec: target_msec,
                buttons: actions.buttons,
                forward: actions.forward,
                side: actions.side,
                up: 0.0,
                angles: Vec3::new(0.0, scenario.yaw, 0.0),
                autojump,
            });
        }
    }

    let spawn = match scenario.spawn {
        Some(origin) => ScriptSpawn::Origin(origin + Vec3::new(0.0, 0.0, 1.0 + scenario.spawn_z)),
        None => ScriptSpawn::Auto {
            dz: scenario.spawn_z,
        },
    };

    Ok(Script {
        scenario: scenario.name.clone(),
        map: scenario.map.clone(),
        spawn,
        rows,
    })
}

impl Script {
    /// Serialise the script as `goldrust-script v1` text.
    pub fn to_text(&self) -> String {
        use std::fmt::Write as _;

        let mut text = String::new();
        let _ = writeln!(text, "{SCRIPT_MAGIC}");
        let _ = writeln!(text, "# scenario={}", self.scenario);
        let _ = writeln!(text, "# map={}", self.map);
        match self.spawn {
            ScriptSpawn::Auto { dz } => {
                let _ = writeln!(text, "# origin_dz={dz:.6}");
            }
            ScriptSpawn::Origin(origin) => {
                let _ = writeln!(
                    text,
                    "# origin={:.6} {:.6} {:.6}",
                    origin.x, origin.y, origin.z
                );
            }
        }
        let _ = writeln!(text, "{SCRIPT_HEADER}");
        for row in &self.rows {
            let _ = writeln!(
                text,
                "{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{}",
                row.tick,
                row.msec,
                row.buttons,
                row.forward,
                row.side,
                row.up,
                row.angles.x,
                row.angles.y,
                row.angles.z,
                i32::from(row.autojump),
            );
        }
        text
    }

    /// Parse `goldrust-script v1` text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some(SCRIPT_MAGIC) {
            return Err("not a goldrust-script v1 file".into());
        }

        let mut scenario = String::new();
        let mut map = String::new();
        let mut spawn = ScriptSpawn::Auto { dz: 0.0 };
        let mut rows = Vec::new();
        let mut seen_header = false;

        for (index, line) in lines.enumerate() {
            let number = index + 2;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(meta) = line.strip_prefix('#') {
                let Some((key, value)) = meta.trim().split_once('=') else {
                    continue;
                };
                match key.trim() {
                    "scenario" => scenario = value.trim().to_string(),
                    "map" => map = value.trim().to_string(),
                    "origin_dz" => {
                        spawn = ScriptSpawn::Auto {
                            dz: value
                                .trim()
                                .parse()
                                .map_err(|_| format!("line {number}: bad origin_dz"))?,
                        };
                    }
                    "origin" => {
                        let parts: Vec<f32> = value
                            .split_whitespace()
                            .map(str::parse)
                            .collect::<Result<_, _>>()
                            .map_err(|_| format!("line {number}: bad origin"))?;
                        let [x, y, z] = parts[..] else {
                            return Err(format!("line {number}: origin needs three numbers"));
                        };
                        spawn = ScriptSpawn::Origin(Vec3::new(x, y, z));
                    }
                    _ => {}
                }
                continue;
            }
            if !seen_header {
                if line != SCRIPT_HEADER {
                    return Err(format!("line {number}: unexpected column header"));
                }
                seen_header = true;
                continue;
            }

            let fields: Vec<&str> = line.split(',').collect();
            if fields.len() != 10 {
                return Err(format!("line {number}: {} columns, want 10", fields.len()));
            }
            let float = |column: usize| -> Result<f32, String> {
                fields[column]
                    .parse()
                    .map_err(|_| format!("line {number}: bad column {column}"))
            };
            let int = |column: usize| -> Result<i32, String> {
                fields[column]
                    .parse()
                    .map_err(|_| format!("line {number}: bad column {column}"))
            };
            let tick: usize = fields[0]
                .parse()
                .map_err(|_| format!("line {number}: bad tick"))?;
            if tick != rows.len() {
                return Err(format!(
                    "line {number}: tick {tick} out of order (want {})",
                    rows.len()
                ));
            }
            let msec = int(1)?;
            if !(1..=MAX_ORACLE_MSEC).contains(&msec) {
                return Err(format!("line {number}: msec {msec} outside 1..=50"));
            }
            rows.push(ScriptRow {
                tick,
                msec,
                buttons: int(2)?,
                forward: float(3)?,
                side: float(4)?,
                up: float(5)?,
                angles: Vec3::new(float(6)?, float(7)?, float(8)?),
                autojump: int(9)? != 0,
            });
        }

        if !seen_header {
            return Err("script has no column header".into());
        }
        if rows.is_empty() {
            return Err("script has no commands".into());
        }
        if map.is_empty() {
            return Err("script has no map".into());
        }
        Ok(Self {
            scenario,
            map,
            spawn,
            rows,
        })
    }
}

/// A command the original `PM_Move` actually consumed (one oracle row).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsumedCmd {
    /// Command duration in milliseconds.
    pub msec: i32,
    /// `IN_*` button bits.
    pub buttons: i32,
    /// Forward move request.
    pub forward: f32,
    /// Side move request.
    pub side: f32,
    /// Up move request.
    pub up: f32,
    /// View angles of the command.
    pub angles: Vec3,
}

/// Why a captured stream does not match its script.
#[derive(Clone, Debug, PartialEq)]
pub enum Mismatch {
    /// The capture has fewer commands than the script.
    Short {
        /// Commands in the script.
        expected: usize,
        /// Commands in the capture.
        found: usize,
    },
    /// One field of one command differs.
    Field {
        /// Command index.
        tick: usize,
        /// Column name.
        field: &'static str,
        /// Value the script asked for.
        expected: String,
        /// Value the original consumed.
        found: String,
    },
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Short { expected, found } => {
                write!(f, "capture has {found} commands, script has {expected}")
            }
            Self::Field {
                tick,
                field,
                expected,
                found,
            } => write!(
                f,
                "tick {tick}: {field} was {found}, the script asked for {expected}"
            ),
        }
    }
}

/// Check that the first `script.rows.len()` captured commands are the script's.
///
/// Extra captured commands after the script are allowed: the oracle can run a
/// few real commands before the engine quits. A row with `autojump` may carry
/// `IN_JUMP` in addition to its scripted buttons, and nothing else.
pub fn verify_consumption(script: &Script, consumed: &[ConsumedCmd]) -> Result<(), Mismatch> {
    if consumed.len() < script.rows.len() {
        return Err(Mismatch::Short {
            expected: script.rows.len(),
            found: consumed.len(),
        });
    }

    for (row, cmd) in script.rows.iter().zip(consumed) {
        let mismatch = |field: &'static str, expected: String, found: String| {
            Err(Mismatch::Field {
                tick: row.tick,
                field,
                expected,
                found,
            })
        };

        if cmd.msec != row.msec {
            return mismatch("msec", row.msec.to_string(), cmd.msec.to_string());
        }
        let buttons_ok = if row.autojump {
            // Only the jump bit may differ from the script.
            cmd.buttons & !IN_JUMP == row.buttons & !IN_JUMP
        } else {
            cmd.buttons == row.buttons
        };
        if !buttons_ok {
            return mismatch("buttons", row.buttons.to_string(), cmd.buttons.to_string());
        }
        for (field, want, got) in [
            ("forward", row.forward, cmd.forward),
            ("side", row.side, cmd.side),
            ("up", row.up, cmd.up),
            ("pitch", row.angles.x, cmd.angles.x),
            ("yaw", row.angles.y, cmd.angles.y),
            ("roll", row.angles.z, cmd.angles.z),
        ] {
            if want != got {
                return mismatch(field, format!("{want:.6}"), format!("{got:.6}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUMP: &str = include_str!("../../../parity/escenarios/jump.scn");
    const BHOP: &str = include_str!("../../../parity/escenarios/bhop.scn");
    const LAND: &str = include_str!("../../../parity/escenarios/land.scn");
    const WALK: &str = include_str!("../../../parity/escenarios/walk_forward.scn");

    fn consumed(script: &Script) -> Vec<ConsumedCmd> {
        script
            .rows
            .iter()
            .map(|row| ConsumedCmd {
                msec: row.msec,
                buttons: row.buttons,
                forward: row.forward,
                side: row.side,
                up: row.up,
                angles: row.angles,
            })
            .collect()
    }

    #[test]
    fn parses_the_jump_scenario() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        assert_eq!(scenario.map, "c1a0");
        assert_eq!(scenario.msec, 50);
        assert_eq!(scenario.ticks, 100);
        assert_eq!(scenario.actions_at(9).buttons, 0);
        assert_eq!(scenario.actions_at(10).buttons, IN_JUMP);
        assert_eq!(scenario.actions_at(11).buttons, IN_JUMP);
        assert_eq!(scenario.actions_at(12).buttons, 0);
    }

    #[test]
    fn later_phase_replaces_the_earlier_one_as_a_whole() {
        // The jump phase replaces the walking phase for its ticks; it does not
        // merge with it, so the forward request is dropped there.
        let text = "map c1a0\nticks 100\ninput 0 59 forward 320\ninput 60 79 jump\ninput 80 99 forward 320\n";
        let scenario = parse_scenario("phases", text).unwrap();
        let before = scenario.actions_at(20);
        assert_eq!((before.forward, before.buttons), (320.0, 0));
        let during = scenario.actions_at(60);
        assert_eq!((during.forward, during.buttons), (0.0, IN_JUMP));
        let after = scenario.actions_at(80);
        assert_eq!((after.forward, after.buttons), (320.0, 0));
    }

    #[test]
    fn rejects_bad_scenarios() {
        assert!(parse_scenario("x", "ticks 5\n").is_err(), "no map");
        assert!(parse_scenario("x", "map c1a0\n").is_err(), "no ticks");
        assert!(parse_scenario("x", "map c1a0\nticks 5\nmsec 0\n").is_err());
        assert!(parse_scenario("x", "map c1a0\nticks 5\nwat 1\n").is_err());
        assert!(parse_scenario("x", "map c1a0\nticks 5\ninput 0 1 sing\n").is_err());
        assert!(parse_scenario("x", "map c1a0\nticks 5\nspawn 1 2\n").is_err());
    }

    #[test]
    fn expansion_keeps_the_simulated_time() {
        // A 100 ms scenario tick is not allowed by the server, so it is split
        // into two 50 ms commands with the same input.
        let text = "map c1a0\nmsec 100\nticks 80\ninput 0 0 nothing\ninput 1 1 jump\n";
        let scenario = parse_scenario("slow", text).unwrap();
        let script = expand(&scenario, 50).unwrap();
        assert_eq!(
            script.rows.len(),
            160,
            "80 ticks of 100 ms become 160 of 50 ms"
        );
        let total: i32 = script.rows.iter().map(|row| row.msec).sum();
        assert_eq!(total, 80 * 100);
        assert!(script.rows.iter().enumerate().all(|(i, row)| row.tick == i));
        // Scenario tick 1 is rows 2 and 3.
        let jumping: Vec<usize> = script
            .rows
            .iter()
            .filter(|row| row.buttons & IN_JUMP != 0)
            .map(|row| row.tick)
            .collect();
        assert_eq!(jumping, vec![2, 3]);
    }

    #[test]
    fn expansion_with_the_same_tick_length_is_one_to_one() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        let script = expand(&scenario, 100);
        assert!(script.is_err(), "100 ms exceeds the 50 ms server limit");
        let script = expand(&scenario, 50).unwrap();
        assert_eq!(
            script.rows.len(),
            scenario.ticks,
            "one command per 50 ms tick"
        );
    }

    #[test]
    fn expansion_rejects_incompatible_tick_lengths() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        assert!(expand(&scenario, 0).is_err());
        assert!(expand(&scenario, 51).is_err());
        assert!(
            expand(&scenario, 30).is_err(),
            "100 is not a multiple of 30"
        );
    }

    #[test]
    fn spawn_rules_follow_the_scenario() {
        let land = parse_scenario("land", LAND).unwrap();
        let script = expand(&land, 50).unwrap();
        assert_eq!(script.spawn, ScriptSpawn::Auto { dz: 32.0 });

        let explicit =
            parse_scenario("x", "map c1a0\nticks 2\nspawn 10 20 30\nspawn_z 4\n").unwrap();
        let script = expand(&explicit, 50).unwrap();
        assert_eq!(
            script.spawn,
            ScriptSpawn::Origin(Vec3::new(10.0, 20.0, 35.0)),
            "origin gets the same +1 and spawn_z the Rust run applies"
        );
    }

    #[test]
    fn bhop_marks_autojump_rows_up_to_the_last_tick() {
        let scenario = parse_scenario("bhop", BHOP).unwrap();
        let script = expand(&scenario, 50).unwrap();
        assert!(script.rows.iter().all(|row| row.autojump));
        assert_eq!(script.rows.len(), scenario.ticks);

        let short = parse_scenario("x", "map c1a0\nticks 4\nbhop 1\n").unwrap();
        let script = expand(&short, 50).unwrap();
        let flags: Vec<bool> = script.rows.iter().map(|row| row.autojump).collect();
        assert_eq!(
            flags,
            vec![true, true, true, true, false, false, false, false]
        );
    }

    #[test]
    fn script_text_round_trips() {
        for text in [JUMP, BHOP, LAND, WALK] {
            let scenario = parse_scenario("scenario", text).unwrap();
            let script = expand(&scenario, 50).unwrap();
            let again = Script::parse(&script.to_text()).unwrap();
            assert_eq!(again.rows, script.rows);
            assert_eq!(again.spawn, script.spawn);
            assert_eq!(again.map, script.map);
            assert_eq!(again.scenario, script.scenario);
        }
    }

    #[test]
    fn script_parser_rejects_malformed_input() {
        assert!(Script::parse("").is_err());
        assert!(Script::parse("# something else\n").is_err());
        let ok = format!("{SCRIPT_MAGIC}\n# map=c1a0\n{SCRIPT_HEADER}\n0,50,0,0,0,0,0,0,0,0\n");
        assert!(Script::parse(&ok).is_ok());
        let long = ok.replace("0,50,", "0,100,");
        assert!(Script::parse(&long).is_err(), "msec above 50");
        let order = ok.replace("\n0,50,", "\n3,50,");
        assert!(Script::parse(&order).is_err(), "ticks must be consecutive");
        let columns = format!("{SCRIPT_MAGIC}\n# map=c1a0\n{SCRIPT_HEADER}\n0,50,0\n");
        assert!(Script::parse(&columns).is_err());
        let empty = format!("{SCRIPT_MAGIC}\n# map=c1a0\n{SCRIPT_HEADER}\n");
        assert!(Script::parse(&empty).is_err());
        let nomap = format!("{SCRIPT_MAGIC}\n{SCRIPT_HEADER}\n0,50,0,0,0,0,0,0,0,0\n");
        assert!(Script::parse(&nomap).is_err());
    }

    #[test]
    fn exact_consumption_verifies() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        let script = expand(&scenario, 50).unwrap();
        let cmds = consumed(&script);
        assert_eq!(verify_consumption(&script, &cmds), Ok(()));
    }

    #[test]
    fn extra_captured_commands_after_the_script_are_allowed() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        let script = expand(&scenario, 50).unwrap();
        let mut cmds = consumed(&script);
        cmds.push(cmds[0]);
        assert_eq!(verify_consumption(&script, &cmds), Ok(()));
    }

    #[test]
    fn a_missing_jump_is_reported_with_its_tick() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        let script = expand(&scenario, 50).unwrap();
        let mut cmds = consumed(&script);
        cmds[10].buttons = 0; // the engine dropped the jump button
        let error = verify_consumption(&script, &cmds).unwrap_err();
        assert_eq!(
            error,
            Mismatch::Field {
                tick: 10,
                field: "buttons",
                expected: IN_JUMP.to_string(),
                found: "0".into(),
            }
        );
        assert!(error.to_string().contains("tick 10"));
    }

    #[test]
    fn a_short_capture_is_reported() {
        let scenario = parse_scenario("jump", JUMP).unwrap();
        let script = expand(&scenario, 50).unwrap();
        let mut cmds = consumed(&script);
        cmds.truncate(50);
        assert_eq!(
            verify_consumption(&script, &cmds),
            Err(Mismatch::Short {
                expected: 100,
                found: 50
            })
        );
    }

    #[test]
    fn float_and_msec_differences_are_caught() {
        let scenario = parse_scenario("walk", WALK).unwrap();
        let script = expand(&scenario, 50).unwrap();

        let mut cmds = consumed(&script);
        cmds[3].forward = 100.0;
        assert!(matches!(
            verify_consumption(&script, &cmds),
            Err(Mismatch::Field {
                field: "forward",
                tick: 3,
                ..
            })
        ));

        let mut cmds = consumed(&script);
        cmds[7].msec = 25;
        assert!(matches!(
            verify_consumption(&script, &cmds),
            Err(Mismatch::Field {
                field: "msec",
                tick: 7,
                ..
            })
        ));

        let mut cmds = consumed(&script);
        cmds[0].angles = Vec3::new(0.0, 123.0, 0.0);
        assert!(matches!(
            verify_consumption(&script, &cmds),
            Err(Mismatch::Field { field: "yaw", .. })
        ));
    }

    #[test]
    fn autojump_rows_may_add_only_the_jump_button() {
        let scenario = parse_scenario("bhop", BHOP).unwrap();
        let script = expand(&scenario, 50).unwrap();

        let mut cmds = consumed(&script);
        cmds[4].buttons |= IN_JUMP;
        assert_eq!(verify_consumption(&script, &cmds), Ok(()));

        cmds[5].buttons |= IN_DUCK;
        assert!(matches!(
            verify_consumption(&script, &cmds),
            Err(Mismatch::Field {
                field: "buttons",
                tick: 5,
                ..
            })
        ));
    }

    #[test]
    fn every_shipped_scenario_expands_and_round_trips() {
        for name in [
            "bhop",
            "crouch",
            "jump",
            "land",
            "stand_still",
            "strafe",
            "walk_backward",
            "walk_forward",
            "wall",
        ] {
            let path = format!(
                "{}/../../parity/escenarios/{name}.scn",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let scenario = parse_scenario(name, &text).unwrap();
            let script = expand(&scenario, 50).unwrap();
            assert_eq!(
                script.rows.iter().map(|r| r.msec as usize).sum::<usize>(),
                scenario.ticks * scenario.msec as usize,
                "{name}: simulated time"
            );
            assert_eq!(
                Script::parse(&script.to_text()).unwrap().rows,
                script.rows,
                "{name}"
            );
        }
    }
}
