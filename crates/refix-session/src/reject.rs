use refix_message::{Invalid, ReadError, Tag};

/// Why a message from the counterparty is rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RejectReason {
    /// A required field is missing.
    RequiredTagMissing(Tag),
    /// The value of a field cannot be read as the data type of the field.
    IncorrectDataFormat(Tag),
}

impl From<ReadError> for RejectReason {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Missing { tag } => RejectReason::RequiredTagMissing(tag),
            ReadError::Invalid { tag } => RejectReason::IncorrectDataFormat(tag),
        }
    }
}

impl<const TAG: u32> From<Invalid<TAG>> for RejectReason {
    fn from(invalid: Invalid<TAG>) -> Self {
        ReadError::from(invalid).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_field_is_rejected_as_a_required_tag_missing() {
        let reason = RejectReason::from(ReadError::Missing { tag: Tag(11) });

        assert_eq!(reason, RejectReason::RequiredTagMissing(Tag(11)));
    }

    #[test]
    fn an_invalid_optional_field_is_rejected_as_an_incorrect_data_format() {
        let reason = RejectReason::from(Invalid::<44>);

        assert_eq!(reason, RejectReason::IncorrectDataFormat(Tag(44)));
    }
}
