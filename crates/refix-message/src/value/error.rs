use crate::Tag;

/// Why a field could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    /// The field is not in the message.
    Missing { tag: Tag },
    /// The field's bytes can't be read as its declared data type.
    Invalid { tag: Tag },
}

impl ReadError {
    /// The tag of the field that could not be read.
    pub fn tag(&self) -> Tag {
        match *self {
            Self::Missing { tag } | Self::Invalid { tag } => tag,
        }
    }
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { tag } => write!(f, "field {tag} is missing"),
            Self::Invalid { tag } => write!(f, "invalid value in field {tag}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// A value outside the range of the type it converts to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutOfRange;

impl std::fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("value out of range")
    }
}

impl std::error::Error for OutOfRange {}
