use refix_message::{InvalidValue, Tag};

/// Why a message from the counterparty is rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RejectReason {
    /// A required field is missing.
    RequiredTagMissing(Tag),
    /// The value of a field cannot be read as the data type of the field.
    IncorrectDataFormat(Tag),
}

impl From<InvalidValue> for RejectReason {
    fn from(error: InvalidValue) -> Self {
        RejectReason::IncorrectDataFormat(error.tag)
    }
}
