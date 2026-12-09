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

/// The bytes of field `TAG` can't be read as its declared data type.
///
/// The error of reading an optional field, which is not an error when absent.
/// It converts into [`ReadError::Invalid`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Invalid<const TAG: u32>;

impl<const TAG: u32> Invalid<TAG> {
    /// The tag of the field that could not be read.
    pub fn tag(&self) -> Tag {
        Tag(TAG)
    }
}

impl<const TAG: u32> From<Invalid<TAG>> for ReadError {
    fn from(invalid: Invalid<TAG>) -> Self {
        Self::Invalid { tag: invalid.tag() }
    }
}

impl<const TAG: u32> std::fmt::Display for Invalid<TAG> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        ReadError::from(*self).fmt(f)
    }
}

impl<const TAG: u32> std::error::Error for Invalid<TAG> {}

/// A value outside the range of the type it converts to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutOfRange;

impl std::fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("value out of range")
    }
}

impl std::error::Error for OutOfRange {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_optional_read_becomes_a_read_error_with_its_tag() {
        let error = ReadError::from(Invalid::<44>);

        assert_eq!(error, ReadError::Invalid { tag: Tag(44) });
    }

    #[test]
    fn an_invalid_optional_read_prints_as_its_read_error() {
        assert_eq!(Invalid::<44>.to_string(), "invalid value in field 44");
    }
}
