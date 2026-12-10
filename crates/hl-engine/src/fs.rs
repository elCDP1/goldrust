//! Half-Life installation discovery and the search path.
//!
//! A GoldSrc installation is a directory that holds `valve/` (and optionally
//! other mod directories). The filesystem looks for a file in this order,
//! as the engine's search path does:
//!
//! 1. loose files under the game directory, on disk;
//! 2. the `*.pak` archives of the game directory, in file-name order.
//!
//! The order is fixed and reported by [`Vfs::find`], so a test can tell where
//! a file came from. Lookup is case-insensitive and uses `/` as the separator,
//! as the engine does on every platform.
//!
//! Nothing here writes to the installation.

use core::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use hl_formats::pak::Pak;

/// Filesystem error.
#[derive(Debug)]
pub enum FsError {
    /// The root directory does not exist.
    MissingRoot(PathBuf),
    /// The root has no game directory with a `maps/` folder.
    MissingGameDir(PathBuf),
    /// A PAK archive is corrupt.
    Pak {
        /// Archive path.
        path: PathBuf,
        /// Parser message.
        message: String,
    },
    /// A read failed.
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Operating-system error.
        error: String,
    },
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRoot(path) => write!(f, "no such directory: {}", path.display()),
            Self::MissingGameDir(path) => {
                write!(f, "{} has no game directory with maps/", path.display())
            }
            Self::Pak { path, message } => write!(f, "{}: {message}", path.display()),
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for FsError {}

/// Where a file was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileOrigin {
    /// A file on disk.
    Loose(PathBuf),
    /// An entry inside a PAK archive.
    Pak {
        /// Archive path.
        archive: PathBuf,
        /// Internal entry name.
        name: String,
    },
}

/// One installation: a root directory and one game directory inside it.
#[derive(Clone, Debug)]
pub struct Install {
    root: PathBuf,
    game_dir: String,
}

impl Install {
    /// Opens the standard `valve` game directory below `root`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, FsError> {
        Self::with_game_dir(root, "valve")
    }

    /// Opens `root/<game_dir>`. The directory must contain `maps/`.
    pub fn with_game_dir(root: impl Into<PathBuf>, game_dir: &str) -> Result<Self, FsError> {
        let root = root.into();
        if !root.is_dir() {
            return Err(FsError::MissingRoot(root));
        }
        let install = Self {
            root,
            game_dir: game_dir.to_string(),
        };
        if !install.game_path().join("maps").is_dir() {
            return Err(FsError::MissingGameDir(install.game_path()));
        }
        Ok(install)
    }

    /// Root of the installation.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Game directory name (`valve`, `bshift`, ...).
    pub fn game_dir(&self) -> &str {
        &self.game_dir
    }

    /// `root/<game_dir>`.
    pub fn game_path(&self) -> PathBuf {
        self.root.join(&self.game_dir)
    }

    /// `root/<game_dir>/maps`.
    pub fn maps_path(&self) -> PathBuf {
        self.game_path().join("maps")
    }
}

/// Lower-case engine path with `/` separators.
pub fn normalize(name: &str) -> String {
    name.replace('\\', "/").to_lowercase()
}

/// Installation search path: loose files, then PAK archives.
pub struct Vfs {
    install: Install,
    paks: Vec<(PathBuf, Pak)>,
}

impl Vfs {
    /// Loads the game directory and every `*.pak` inside it.
    pub fn open(install: Install) -> Result<Self, FsError> {
        let mut archives = Vec::new();
        let game = install.game_path();
        let entries = fs::read_dir(&game).map_err(|error| FsError::Io {
            path: game.clone(),
            error: error.to_string(),
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pak"))
            {
                continue;
            }
            let data = fs::read(&path).map_err(|error| FsError::Io {
                path: path.clone(),
                error: error.to_string(),
            })?;
            let pak = Pak::parse(data).map_err(|error| FsError::Pak {
                path: path.clone(),
                message: error.to_string(),
            })?;
            archives.push((path, pak));
        }
        archives.sort_by(|left, right| left.0.cmp(&right.0));
        Ok(Self {
            install,
            paks: archives,
        })
    }

    /// The installation this VFS reads.
    pub fn install(&self) -> &Install {
        &self.install
    }

    /// Number of loaded PAK archives.
    pub fn pak_count(&self) -> usize {
        self.paks.len()
    }

    /// Finds a file without reading it.
    pub fn find(&self, name: &str) -> Option<FileOrigin> {
        let wanted = normalize(name);
        let loose = self.install.game_path().join(&wanted);
        if loose.is_file() {
            return Some(FileOrigin::Loose(loose));
        }
        for (path, pak) in &self.paks {
            if let Some(entry) = pak.entries().iter().find(|e| normalize(&e.name) == wanted) {
                return Some(FileOrigin::Pak {
                    archive: path.clone(),
                    name: entry.name.clone(),
                });
            }
        }
        None
    }

    /// Reads a file, or returns `None` when it is absent.
    ///
    /// A read error on a file that exists is reported as `Err`.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, FsError> {
        match self.find(name) {
            None => Ok(None),
            Some(FileOrigin::Loose(path)) => {
                fs::read(&path).map(Some).map_err(|error| FsError::Io {
                    path,
                    error: error.to_string(),
                })
            }
            Some(FileOrigin::Pak { archive, name }) => {
                let pak = self
                    .paks
                    .iter()
                    .find(|(path, _)| *path == archive)
                    .map(|(_, pak)| pak)
                    .ok_or_else(|| FsError::Pak {
                        path: archive.clone(),
                        message: "archive vanished from the index".into(),
                    })?;
                let entry = pak
                    .entries()
                    .iter()
                    .find(|entry| entry.name == name)
                    .ok_or_else(|| FsError::Pak {
                        path: archive.clone(),
                        message: "entry vanished from the archive".into(),
                    })?;
                Ok(Some(pak.read(entry).to_vec()))
            }
        }
    }

    /// Reads a map by name (`c1a0` or `maps/c1a0.bsp`).
    pub fn read_map(&self, name: &str) -> Result<Option<Vec<u8>>, FsError> {
        let name = name.trim_end_matches(".bsp");
        self.read(&format!("maps/{name}.bsp"))
    }

    /// Every map name found on disk and in the archives, sorted and unique.
    pub fn maps(&self) -> Vec<String> {
        self.list("maps", "bsp")
    }

    /// Names of the files in `dir` with `extension`, without the directory.
    pub fn list(&self, dir: &str, extension: &str) -> Vec<String> {
        let mut names = Vec::new();
        let prefix = format!("{}/", normalize(dir));
        let suffix = format!(".{}", extension.to_lowercase());

        if let Ok(entries) = fs::read_dir(self.install.game_path().join(dir)) {
            for entry in entries.flatten() {
                let path = entry.path();
                let matches = path
                    .extension()
                    .is_some_and(|value| value.to_string_lossy().eq_ignore_ascii_case(extension));
                if matches {
                    if let Some(stem) = path.file_stem() {
                        names.push(stem.to_string_lossy().to_string());
                    }
                }
            }
        }
        for (_, pak) in &self.paks {
            for entry in pak.entries() {
                let name = normalize(&entry.name);
                if let Some(rest) = name.strip_prefix(&prefix) {
                    if rest.ends_with(&suffix) && !rest[..rest.len() - suffix.len()].contains('/') {
                        names.push(rest[..rest.len() - suffix.len()].to_string());
                    }
                }
            }
        }
        names.sort();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal PAK with one entry, so the archive path is tested
    /// without the user's assets.
    fn write_pak(path: &Path, name: &str, contents: &[u8]) {
        let mut data = Vec::new();
        data.extend_from_slice(b"PACK");
        let directory = 12usize;
        let payload = directory + 64;
        data.extend_from_slice(&(directory as u32).to_le_bytes());
        data.extend_from_slice(&(64u32).to_le_bytes());
        let mut entry = [0u8; 64];
        entry[..name.len()].copy_from_slice(name.as_bytes());
        entry[56..60].copy_from_slice(&(payload as u32).to_le_bytes());
        entry[60..64].copy_from_slice(&(contents.len() as u32).to_le_bytes());
        data.extend_from_slice(&entry);
        data.extend_from_slice(contents);
        fs::write(path, data).unwrap();
    }

    fn temp_install(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("hl-engine-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("valve/maps")).unwrap();
        root
    }

    #[test]
    fn missing_installation_is_reported() {
        let root = std::env::temp_dir().join("hl-engine-definitely-missing");
        assert!(matches!(Install::open(root), Err(FsError::MissingRoot(_))));
    }

    #[test]
    fn loose_files_come_before_archives() {
        let root = temp_install("loose");
        write_pak(&root.join("valve/halflife.pak"), "sound/a.wav", b"pak");
        fs::write(root.join("valve/sound-a.wav"), b"loose").unwrap();

        let vfs = Vfs::open(Install::open(&root).unwrap()).unwrap();
        assert_eq!(vfs.pak_count(), 1);
        assert_eq!(
            vfs.read("sound/a.wav").unwrap().as_deref(),
            Some(&b"pak"[..])
        );
        assert!(matches!(
            vfs.find("sound/a.wav"),
            Some(FileOrigin::Pak { .. })
        ));

        // Loose files win when both exist.
        fs::create_dir_all(root.join("valve/sound")).unwrap();
        fs::write(root.join("valve/sound/a.wav"), b"loose").unwrap();
        assert_eq!(
            vfs.read("sound/a.wav").unwrap().as_deref(),
            Some(&b"loose"[..])
        );
        assert!(matches!(
            vfs.find("SOUND\\A.WAV"),
            Some(FileOrigin::Loose(_))
        ));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn lists_maps_from_disk_and_archives() {
        let root = temp_install("maps");
        fs::write(root.join("valve/maps/c1a0.bsp"), b"x").unwrap();
        write_pak(&root.join("valve/extras.pak"), "maps/c2a1.bsp", b"y");

        let vfs = Vfs::open(Install::open(&root).unwrap()).unwrap();
        assert_eq!(vfs.maps(), vec!["c1a0".to_string(), "c2a1".to_string()]);
        assert_eq!(vfs.read_map("c2a1").unwrap().as_deref(), Some(&b"y"[..]));
        assert!(vfs.read("maps/missing.bsp").unwrap().is_none());

        let _ = fs::remove_dir_all(root);
    }
}
