//! Integrated headless session: engine, map, game and frame clock.
//!
//! This is the first place where the engine and game crates work together.
//! It owns the installation, the current map and the running game, and it
//! advances them on a fixed frame rate. Rendering and input devices are still
//! outside this crate.

use core::fmt;

use hl_engine::{Config, Engine, FrameClock, Map, MapError};
use hl_physics::Usercmd;

use crate::game::{Game, GameError, TickReport};

/// Session start-up or map-loading error.
#[derive(Debug)]
pub enum SessionError {
    /// Engine start failed.
    Engine(hl_engine::EngineError),
    /// Map load failed.
    Map(MapError),
    /// Game start failed.
    Game(GameError),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(error) => write!(f, "engine: {error}"),
            Self::Map(error) => write!(f, "map: {error}"),
            Self::Game(error) => write!(f, "game: {error}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<hl_engine::EngineError> for SessionError {
    fn from(error: hl_engine::EngineError) -> Self {
        Self::Engine(error)
    }
}

impl From<MapError> for SessionError {
    fn from(error: MapError) -> Self {
        Self::Map(error)
    }
}

impl From<GameError> for SessionError {
    fn from(error: GameError) -> Self {
        Self::Game(error)
    }
}

/// A running headless game session.
pub struct Session {
    engine: Engine,
    map_name: String,
    map: Map,
    game: Game,
    clock: FrameClock,
}

impl Session {
    /// Starts the engine, loads `map_name` and spawns the player.
    pub fn start(config: Config, map_name: &str) -> Result<Self, SessionError> {
        let engine = Engine::start(config)?;
        let map = engine.load_map(map_name)?;
        let game = Game::new(&map)?;
        Ok(Self {
            engine,
            map_name: map.name().to_string(),
            map,
            game,
            clock: FrameClock::default_server(),
        })
    }

    /// Loads another map and resets the game and clock.
    pub fn load_map(&mut self, name: &str) -> Result<(), SessionError> {
        let map = self.engine.load_map(name)?;
        let game = Game::new(&map)?;
        self.map_name = map.name().to_string();
        self.map = map;
        self.game = game;
        self.clock = FrameClock::default_server();
        Ok(())
    }

    /// Engine.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Loaded map.
    pub fn map(&self) -> &Map {
        &self.map
    }

    /// Map name.
    pub fn map_name(&self) -> &str {
        &self.map_name
    }

    /// Game world.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Game world, mutable.
    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    /// Frame clock.
    pub fn clock(&self) -> &FrameClock {
        &self.clock
    }

    /// Runs one fixed frame with `command`.
    pub fn frame(&mut self, command: Usercmd) -> TickReport {
        self.clock.step();
        self.game.run_tick(command)
    }

    /// Runs `ticks` frames, calling `command` before each one.
    pub fn run(
        &mut self,
        ticks: usize,
        mut command: impl FnMut(&Session) -> Usercmd,
    ) -> Vec<TickReport> {
        let mut reports = Vec::with_capacity(ticks);
        for _ in 0..ticks {
            let cmd = command(self);
            reports.push(self.frame(cmd));
        }
        reports
    }
}

// Keep an unused import useful for callers that build commands.
impl Session {
    /// Builds a zero command for a frame.
    pub fn zero_command(msec: i32) -> Usercmd {
        Usercmd {
            msec,
            ..Usercmd::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_error_display() {
        let error = SessionError::Game(GameError::NoSpawn);
        assert!(error.to_string().contains("game"));
    }
}
