//! GoldSrc entity lump: `{ "classname" "worldspawn" ... }` blocks.
//!
//! Every BSP map stores its entity list as text in lump 0. The list is the
//! map's spawn input: the engine and the game library read it in order, and
//! the world model is the first block (`worldspawn`).
//!
//! This parser only reads the text. It does not spawn anything and it assigns
//! no edict numbers: those depend on the game library, which removes and
//! reorders entities at spawn time. Callers that need an entity number get it
//! from the block index here, and must not treat it as an edict number.
//!
//! Values are decoded as UTF-8 with invalid bytes replaced, because some maps
//! (`c1a3d.bsp`) store Latin-1 text. Keys and numbers are ASCII and unchanged.
//!
//! Reference: `SV_LoadEntities` in Xash3D FWGS and `CBaseEntity::KeyValue`
//! in the Half-Life SDK. No decompiler code is copied.

use crate::{FormatError, Result};
use hl_math::Vec3;

/// One `{ ... }` block of the entity lump.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entity {
    keys: Vec<(String, String)>,
}

impl Entity {
    /// `classname` value, or `""` when the block has none.
    pub fn classname(&self) -> &str {
        self.get("classname").unwrap_or("")
    }

    /// Value of `key` (the first pair with that name), as the engine's
    /// `ValueForKey` returns it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// All pairs, in file order.
    pub fn keys(&self) -> &[(String, String)] {
        &self.keys
    }

    /// `origin` as a vector, or `None` when absent or malformed.
    pub fn origin(&self) -> Option<Vec3> {
        parse_vec3(self.get("origin")?)
    }

    /// `angles` as a vector, or `None` when absent or malformed.
    pub fn angles(&self) -> Option<Vec3> {
        parse_vec3(self.get("angles")?)
    }

    /// BSP submodel index from `model "*N"`, or `None` for point entities.
    pub fn model_index(&self) -> Option<usize> {
        self.get("model")?.strip_prefix('*')?.parse().ok()
    }

    /// `spawnflags` as an integer, or 0.
    pub fn spawn_flags(&self) -> i32 {
        self.get("spawnflags")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// `true` for the world model block.
    pub fn is_worldspawn(&self) -> bool {
        self.classname() == "worldspawn"
    }
}

fn parse_vec3(text: &str) -> Option<Vec3> {
    let mut parts = text.split_whitespace();
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let z = parts.next()?.parse().ok()?;
    Some(Vec3::new(x, y, z))
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    /// Skips whitespace and `//` line comments.
    fn skip_space(&mut self) {
        loop {
            match self.peek() {
                Some(0 | b' ' | b'\t' | b'\r' | b'\n') => self.pos += 1,
                Some(b'/') if self.bytes.get(self.pos + 1) == Some(&b'/') => {
                    while let Some(byte) = self.peek() {
                        self.pos += 1;
                        if byte == b'\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn quoted(&mut self) -> Result<String> {
        if self.peek() != Some(b'"') {
            return Err(FormatError::InvalidData("entity key or value has no quote"));
        }
        self.pos += 1;
        let start = self.pos;
        while let Some(byte) = self.peek() {
            self.pos += 1;
            if byte == b'"' {
                return Ok(String::from_utf8_lossy(&self.bytes[start..self.pos - 1]).into_owned());
            }
        }
        Err(FormatError::InvalidData("entity string is not closed"))
    }
}

/// Parses an entity lump. The first block is normally `worldspawn`.
///
/// Returns `InvalidData` for an unclosed block, an unclosed quote or a pair
/// without a value. It never panics on malformed input.
pub fn parse(bytes: &[u8]) -> Result<Vec<Entity>> {
    let mut cursor = Cursor { bytes, pos: 0 };
    let mut entities = Vec::new();

    loop {
        cursor.skip_space();
        match cursor.peek() {
            None => break,
            Some(b'{') => cursor.pos += 1,
            Some(_) => {
                return Err(FormatError::InvalidData(
                    "entity lump does not start with `{`",
                ));
            }
        }

        let mut entity = Entity::default();
        loop {
            cursor.skip_space();
            match cursor.peek() {
                None => {
                    return Err(FormatError::InvalidData("entity block is not closed"));
                }
                Some(b'}') => {
                    cursor.pos += 1;
                    break;
                }
                Some(b'"') => {
                    let key = cursor.quoted()?;
                    cursor.skip_space();
                    let value = cursor.quoted()?;
                    entity.keys.push((key, value));
                }
                Some(_) => {
                    return Err(FormatError::InvalidData(
                        "entity block holds something that is not a key pair",
                    ));
                }
            }
        }
        entities.push(entity);
    }

    Ok(entities)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = "\
{\n\"classname\" \"worldspawn\"\n\"message\" \"C1A0\"\n}\n\
{\n\"classname\" \"func_door\"\n\"model\" \"*3\"\n\"origin\" \"10 20 30\"\n\"angles\" \"0 90 0\"\n\"spawnflags\" \"8\"\n}\n\
{\n\"classname\" \"info_player_start\"\n\"origin\" \"484 318 -203\"\n}\n";

    #[test]
    fn reads_blocks_in_file_order() {
        let entities = parse(MAP.as_bytes()).unwrap();
        assert_eq!(entities.len(), 3);
        assert!(entities[0].is_worldspawn());
        assert_eq!(entities[1].classname(), "func_door");
        assert_eq!(entities[2].classname(), "info_player_start");
    }

    #[test]
    fn reads_values_with_spaces_and_numbers() {
        let entities = parse(MAP.as_bytes()).unwrap();
        let door = &entities[1];
        assert_eq!(door.get("message"), None);
        assert_eq!(door.model_index(), Some(3));
        assert_eq!(door.origin(), Some(Vec3::new(10.0, 20.0, 30.0)));
        assert_eq!(door.angles(), Some(Vec3::new(0.0, 90.0, 0.0)));
        assert_eq!(door.spawn_flags(), 8);
        assert_eq!(entities[0].get("message"), Some("C1A0"));
    }

    #[test]
    fn point_entities_have_no_model_index() {
        let entities = parse(MAP.as_bytes()).unwrap();
        assert_eq!(entities[2].model_index(), None);
        assert_eq!(entities[2].spawn_flags(), 0);
        assert_eq!(entities[0].model_index(), None);
    }

    #[test]
    fn tolerates_comments_and_latin1() {
        let text = b"// map header\n{ \"classname\" \"worldspawn\" \"note\" \"caf\xe9\" }\n";
        let entities = parse(text).unwrap();
        assert_eq!(entities.len(), 1);
        assert!(entities[0].get("note").unwrap().starts_with("caf"));
    }

    #[test]
    fn rejects_unclosed_blocks_and_quotes() {
        assert!(parse(b"{ \"classname\" \"worldspawn\"").is_err());
        assert!(parse(b"{ \"classname\" \"worldspawn\" } }").is_err());
        assert!(parse(b"{ \"classname\" }").is_err());
        assert!(parse(b"\"classname\" \"worldspawn\"").is_err());
    }

    #[test]
    fn tolerates_nul_padding_used_by_some_maps() {
        let entities = parse(b"\0\0{ \"classname\" \"worldspawn\" }\0").unwrap();
        assert_eq!(entities.len(), 1);
        assert!(entities[0].is_worldspawn());
    }

    #[test]
    fn empty_lump_is_empty() {
        assert_eq!(parse(b"").unwrap(), Vec::new());
        assert_eq!(parse(b"  \n\t").unwrap(), Vec::new());
    }
}
