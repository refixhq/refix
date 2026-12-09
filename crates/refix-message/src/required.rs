use crate::{Invalid, ReadError, Tag};

/// Requires an optional read where it is made.
///
/// A generated accessor for an optional field reads `Ok(None)` when the field
/// is absent. `required` makes that [`ReadError::Missing`] with the field's
/// tag.
pub trait Required {
    /// What the read gives when the field is present.
    type Value;

    /// The value, or [`ReadError::Missing`] when the field is absent.
    fn required(self) -> Result<Self::Value, ReadError>;
}

impl<T, const TAG: u32> Required for Result<Option<T>, Invalid<TAG>> {
    type Value = T;

    fn required(self) -> Result<T, ReadError> {
        match self {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(ReadError::Missing { tag: Tag(TAG) }),
            Err(invalid) => Err(invalid.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_present_field_is_its_value() {
        let read: Result<Option<&str>, Invalid<11>> = Ok(Some("ORDER-1"));

        assert_eq!(read.required(), Ok("ORDER-1"));
    }

    #[test]
    fn an_absent_field_is_missing_with_its_tag() {
        let read: Result<Option<&str>, Invalid<11>> = Ok(None);

        assert_eq!(read.required(), Err(ReadError::Missing { tag: Tag(11) }));
    }

    #[test]
    fn an_invalid_field_stays_invalid() {
        let read: Result<Option<&str>, Invalid<11>> = Err(Invalid);

        assert_eq!(read.required(), Err(ReadError::Invalid { tag: Tag(11) }));
    }
}
