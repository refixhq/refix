use crate::Tag;
use std::fmt;

/// A field or a group that cannot be written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteError {
    /// The value is empty.
    EmptyValue { tag: Tag },
    /// The value holds the field separator.
    SeparatorInValue { tag: Tag },
    /// One of the values of a multiple-value field holds a space.
    SpaceInValue { tag: Tag },
    /// The field is one that framing writes itself.
    ReservedTag { tag: Tag },
    /// The field is one that a session writes, in a body.
    SessionTag { tag: Tag },
    /// An instance of a group does not start with its delimiter.
    MissingDelimiter { tag: Tag },
    /// An instance of a group holds its delimiter twice.
    RepeatedDelimiter { tag: Tag },
    /// A required group has no instances.
    EmptyGroup { tag: Tag },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::EmptyValue { tag } => write!(f, "empty value for field {tag}"),
            WriteError::SeparatorInValue { tag } => {
                write!(f, "separator in the value for field {tag}")
            }
            WriteError::SpaceInValue { tag } => write!(f, "space in a value for field {tag}"),
            WriteError::ReservedTag { tag } => write!(f, "field {tag} is written by framing"),
            WriteError::SessionTag { tag } => write!(f, "field {tag} is written by the session"),
            WriteError::MissingDelimiter { tag } => {
                write!(f, "a group instance does not start with field {tag}")
            }
            WriteError::RepeatedDelimiter { tag } => {
                write!(
                    f,
                    "a group instance holds field {tag}, which starts it, twice"
                )
            }
            WriteError::EmptyGroup { tag } => write!(f, "group {tag} has no instances"),
        }
    }
}

impl std::error::Error for WriteError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_each_error() {
        let cases = [
            (
                WriteError::EmptyValue { tag: Tag(58) },
                "empty value for field 58",
            ),
            (
                WriteError::SeparatorInValue { tag: Tag(58) },
                "separator in the value for field 58",
            ),
            (
                WriteError::SpaceInValue { tag: Tag(18) },
                "space in a value for field 18",
            ),
            (
                WriteError::ReservedTag { tag: Tag(35) },
                "field 35 is written by framing",
            ),
            (
                WriteError::SessionTag { tag: Tag(34) },
                "field 34 is written by the session",
            ),
            (
                WriteError::MissingDelimiter { tag: Tag(448) },
                "a group instance does not start with field 448",
            ),
            (
                WriteError::RepeatedDelimiter { tag: Tag(448) },
                "a group instance holds field 448, which starts it, twice",
            ),
            (
                WriteError::EmptyGroup { tag: Tag(146) },
                "group 146 has no instances",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }
}
