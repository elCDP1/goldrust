//! Parse errors for the GoldSrc formats.
//!
//! Every parser returns `Result` with this type: no panics and no
//! out-of-bounds reads, even with truncated or corrupt files.

use core::fmt;

/// Error while reading a format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The file or lump ends before the format requires.
    Truncated {
        /// Offset where the read started.
        offset: usize,
        /// Bytes requested.
        needed: usize,
        /// Bytes remaining.
        available: usize,
    },
    /// The signature (`magic`) is not the expected one.
    BadMagic {
        /// Expected signature, in ASCII.
        expected: &'static str,
        /// First four bytes found.
        found: [u8; 4],
    },
    /// The format version is not supported.
    BadVersion { expected: i32, found: i32 },
    /// An offset or size points outside the file.
    BadOffset {
        offset: usize,
        size: usize,
        len: usize,
    },
    /// The content breaks a format invariant (non-multiple size, invalid
    /// name, index outside a table...).
    InvalidData(&'static str),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated {
                offset,
                needed,
                available,
            } => write!(
                f,
                "truncated data at byte {offset}: needed {needed}, {available} left"
            ),
            Self::BadMagic { expected, found } => {
                write!(f, "bad signature: expected {expected}, found {found:?}")
            }
            Self::BadVersion { expected, found } => {
                write!(f, "bad version: expected {expected}, found {found}")
            }
            Self::BadOffset { offset, size, len } => {
                write!(f, "offset outside the file: {offset} + {size} > {len}")
            }
            Self::InvalidData(message) => write!(f, "invalid data: {message}"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Result of a format parser.
pub type Result<T> = core::result::Result<T, FormatError>;
