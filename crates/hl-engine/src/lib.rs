//! Engine foundation: installation filesystem, map loading and headless start.
//!
//! This crate is the first real engine layer. It owns three things:
//!
//! - [`fs`]: installation discovery and the search path (loose files, then
//!   PAK archives), case-insensitive as the engine is;
//! - [`map`]: the runtime map (BSP, entity list, collision world);
//! - [`Engine`]: the start-up object that validates a configuration and hands
//!   out maps. It has no window, no renderer and no sound yet.
//!
//! The engine does **not** contain game rules. It loads a map and answers
//! questions about it; `hl-game` spawns entities and runs a frame.
//!
//! No path is hard-coded: the installation root comes from the caller, which
//! reads `HL_ASSETS_DIR` or `config.local.toml`.
//!
//! Reference behaviour: `FS_AddGameDirectory` / `FS_FindFile` in Xash3D FWGS
//! and `SV_SpawnServer`'s map load order. No code is copied.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod clock;
pub mod console;
pub mod fs;
pub mod map;

use core::fmt;
use std::path::PathBuf;

pub use clock::FrameClock;
pub use console::{CVAR_ARCHIVE, CVAR_READ_ONLY, CVAR_SERVER, Console, ConsoleError, Cvar};
pub use fs::{FileOrigin, FsError, Install, Vfs};
pub use map::{Map, MapError};

/// Engine start-up configuration.
#[derive(Clone, Debug)]
pub struct Config {
    /// Directory that contains `valve/`, normally `HL_ASSETS_DIR`.
    pub assets_root: PathBuf,
    /// Game directory inside the installation.
    pub game_dir: String,
}

impl Config {
    /// Configuration for the standard `valve` game directory.
    pub fn new(assets_root: impl Into<PathBuf>) -> Self {
        Self {
            assets_root: assets_root.into(),
            game_dir: "valve".to_string(),
        }
    }

    /// Configuration for another game directory (`bshift`, `gearbox`, ...).
    pub fn with_game_dir(assets_root: impl Into<PathBuf>, game_dir: &str) -> Self {
        Self {
            assets_root: assets_root.into(),
            game_dir: game_dir.to_string(),
        }
    }
}

/// Start-up error.
#[derive(Debug)]
pub enum EngineError {
    /// The installation or its filesystem is invalid.
    Filesystem(FsError),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Filesystem(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<FsError> for EngineError {
    fn from(error: FsError) -> Self {
        Self::Filesystem(error)
    }
}

/// Started engine: an open installation, its search path and console.
pub struct Engine {
    vfs: Vfs,
    console: Console,
}

impl Engine {
    /// Validates the installation and opens every PAK archive.
    pub fn start(config: Config) -> Result<Self, EngineError> {
        let install = Install::with_game_dir(config.assets_root, &config.game_dir)?;
        let mut console = Console::new();
        console.register_cvar(Cvar::new(
            "host_framerate",
            "0.05",
            CVAR_ARCHIVE,
            "fixed server frame time in seconds",
        ));
        Ok(Self {
            vfs: Vfs::open(install)?,
            console,
        })
    }

    /// Search path.
    pub fn vfs(&self) -> &Vfs {
        &self.vfs
    }

    /// Console.
    pub fn console(&self) -> &Console {
        &self.console
    }

    /// Console, mutable.
    pub fn console_mut(&mut self) -> &mut Console {
        &mut self.console
    }

    /// Map names available in the installation, sorted.
    pub fn maps(&self) -> Vec<String> {
        self.vfs.maps()
    }

    /// Loads one map through the search path.
    pub fn load_map(&self, name: &str) -> Result<Map, MapError> {
        Map::load(&self.vfs, name)
    }
}
