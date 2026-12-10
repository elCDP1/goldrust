//! Console variables and command dispatch.
//!
//! This is the first engine-side console. It keeps cvars in a sorted map and
//! dispatches a typed command line to either a registered cvar or a registered
//! command. It does not yet read configuration files or expose a window.

use core::fmt;
use std::collections::BTreeMap;

/// Flags for a console variable.
pub const CVAR_ARCHIVE: u32 = 1 << 0;
pub const CVAR_READ_ONLY: u32 = 1 << 1;
pub const CVAR_SERVER: u32 = 1 << 2;

/// Console error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleError {
    /// The command or variable does not exist.
    Unknown(String),
    /// The variable is read-only.
    ReadOnly(String),
    /// The value could not be accepted.
    InvalidValue(String),
}

impl fmt::Display for ConsoleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(name) => write!(f, "unknown command or variable: {name}"),
            Self::ReadOnly(name) => write!(f, "variable is read-only: {name}"),
            Self::InvalidValue(message) => write!(f, "invalid value: {message}"),
        }
    }
}

impl std::error::Error for ConsoleError {}

/// One console variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cvar {
    /// Variable name.
    pub name: String,
    /// Current value.
    pub value: String,
    /// Default value.
    pub default_value: String,
    /// Flags.
    pub flags: u32,
    /// Help text.
    pub description: String,
}

impl Cvar {
    /// Creates a cvar with `value` set to `default_value`.
    pub fn new(name: &str, default_value: &str, flags: u32, description: &str) -> Self {
        Self {
            name: name.to_string(),
            value: default_value.to_string(),
            default_value: default_value.to_string(),
            flags,
            description: description.to_string(),
        }
    }

    /// `true` when the cvar may not be changed at run time.
    pub fn read_only(&self) -> bool {
        self.flags & CVAR_READ_ONLY != 0
    }
}

/// Callback type for a console command.
type CommandCallback = Box<dyn FnMut(&[&str]) -> Result<String, String>>;

/// Engine console.
pub struct Console {
    cvars: BTreeMap<String, Cvar>,
    commands: BTreeMap<String, CommandCallback>,
}

impl Console {
    /// Empty console.
    pub fn new() -> Self {
        Self {
            cvars: BTreeMap::new(),
            commands: BTreeMap::new(),
        }
    }

    /// Registers a cvar. Replacing an existing one keeps its current value.
    pub fn register_cvar(&mut self, cvar: Cvar) {
        if let Some(existing) = self.cvars.get_mut(&cvar.name) {
            existing.default_value = cvar.default_value;
            existing.flags = cvar.flags;
            existing.description = cvar.description;
        } else {
            self.cvars.insert(cvar.name.clone(), cvar);
        }
    }

    /// Registers a command callback.
    pub fn register_command<F>(&mut self, name: &str, callback: F)
    where
        F: FnMut(&[&str]) -> Result<String, String> + 'static,
    {
        self.commands.insert(name.to_string(), Box::new(callback));
    }

    /// Borrows a cvar.
    pub fn cvar(&self, name: &str) -> Option<&Cvar> {
        self.cvars.get(name)
    }

    /// Current value of a cvar.
    pub fn get_cvar(&self, name: &str) -> Option<&str> {
        self.cvars.get(name).map(|cvar| cvar.value.as_str())
    }

    /// Sets a cvar value.
    pub fn set_cvar(&mut self, name: &str, value: &str) -> Result<(), ConsoleError> {
        let cvar = self
            .cvars
            .get_mut(name)
            .ok_or_else(|| ConsoleError::Unknown(name.to_string()))?;
        if cvar.read_only() {
            return Err(ConsoleError::ReadOnly(name.to_string()));
        }
        cvar.value = value.to_string();
        Ok(())
    }

    /// Resets a cvar to its default.
    pub fn reset_cvar(&mut self, name: &str) -> Result<(), ConsoleError> {
        let cvar = self
            .cvars
            .get_mut(name)
            .ok_or_else(|| ConsoleError::Unknown(name.to_string()))?;
        if cvar.read_only() {
            return Err(ConsoleError::ReadOnly(name.to_string()));
        }
        let default = cvar.default_value.clone();
        cvar.value = default;
        Ok(())
    }

    /// Executes one console line.
    pub fn execute(&mut self, line: &str) -> Result<String, ConsoleError> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(String::new());
        }
        let name = parts[0];
        if self.cvars.contains_key(name) {
            if parts.len() == 1 {
                return Ok(self.cvars.get(name).unwrap().value.clone());
            }
            self.set_cvar(name, parts[1])?;
            return Ok(self.cvars.get(name).unwrap().value.clone());
        }
        if let Some(command) = self.commands.get_mut(name) {
            return command(&parts[1..]).map_err(ConsoleError::InvalidValue);
        }
        Err(ConsoleError::Unknown(name.to_string()))
    }

    /// Number of registered cvars.
    pub fn cvar_count(&self) -> usize {
        self.cvars.len()
    }

    /// Number of registered commands.
    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    /// Cvar names in sorted order.
    pub fn cvar_names(&self) -> Vec<String> {
        self.cvars.keys().cloned().collect()
    }
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cvar_get_and_set() {
        let mut console = Console::new();
        console.register_cvar(Cvar::new("developer", "0", 0, "developer mode"));
        assert_eq!(console.get_cvar("developer"), Some("0"));
        console.execute("developer 1").unwrap();
        assert_eq!(console.get_cvar("developer"), Some("1"));
        assert_eq!(console.execute("developer").unwrap(), "1");
    }

    #[test]
    fn read_only_cvar_cannot_change() {
        let mut console = Console::new();
        console.register_cvar(Cvar::new("version", "1", CVAR_READ_ONLY, "version"));
        assert!(matches!(
            console.execute("version 2"),
            Err(ConsoleError::ReadOnly(_))
        ));
    }

    #[test]
    fn unknown_command_is_reported() {
        let mut console = Console::new();
        assert!(matches!(
            console.execute("nope"),
            Err(ConsoleError::Unknown(_))
        ));
    }

    #[test]
    fn command_callback_runs() {
        let mut console = Console::new();
        console.register_command("echo", |args| Ok(args.join(" ")));
        assert_eq!(console.execute("echo hello world").unwrap(), "hello world");
    }
}
