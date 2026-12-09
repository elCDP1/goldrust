//! Errores de parseo de los formatos GoldSrc.
//!
//! Todos los parsers devuelven `Result` con este tipo: nunca hay pánicos ni
//! lecturas fuera de límites, ni siquiera con archivos truncados o corruptos.

use core::fmt;

/// Error de lectura de un formato.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// El fichero o el lump termina antes de lo que el formato pide.
    Truncated {
        /// Posición donde empezaba la lectura.
        offset: usize,
        /// Bytes que se pedían.
        needed: usize,
        /// Bytes que quedaban.
        available: usize,
    },
    /// La firma (`magic`) no es la esperada.
    BadMagic {
        /// Firma esperada, en ASCII.
        expected: &'static str,
        /// Cuatro primeros bytes encontrados.
        found: [u8; 4],
    },
    /// La versión del formato no es la soportada.
    BadVersion { expected: i32, found: i32 },
    /// Un desplazamiento o tamaño apunta fuera del fichero.
    BadOffset {
        offset: usize,
        size: usize,
        len: usize,
    },
    /// El contenido no cumple una invariante del formato (tamaño no múltiplo,
    /// nombre inválido, índice fuera de tabla...).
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
                "datos truncados en el byte {offset}: se pedían {needed} y quedaban {available}"
            ),
            Self::BadMagic { expected, found } => {
                write!(
                    f,
                    "firma incorrecta: se esperaba {expected}, se encontró {found:?}"
                )
            }
            Self::BadVersion { expected, found } => {
                write!(
                    f,
                    "versión incorrecta: se esperaba {expected}, se encontró {found}"
                )
            }
            Self::BadOffset { offset, size, len } => write!(
                f,
                "desplazamiento fuera del fichero: {offset} + {size} > {len}"
            ),
            Self::InvalidData(message) => write!(f, "datos inválidos: {message}"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Resultado de un parser de formato.
pub type Result<T> = core::result::Result<T, FormatError>;
