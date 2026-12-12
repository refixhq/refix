use refix_message::{RawMessage, Tag};

/// The header fields the session reads from every message it receives.
pub(crate) struct Header<'a> {
    pub(crate) msg_type: &'a [u8],
    pub(crate) sender_comp_id: &'a [u8],
    pub(crate) target_comp_id: &'a [u8],
    pub(crate) sequence: u64,
}

impl<'a> Header<'a> {
    /// Reads the header of `message`, or `None` when a field is missing or invalid.
    pub(crate) fn read(message: &'a RawMessage) -> Option<Self> {
        Some(Self {
            msg_type: message
                .get(Tag::MSG_TYPE)
                .filter(|value| !value.is_empty())?,
            sender_comp_id: message.get(Tag::SENDER_COMP_ID)?,
            target_comp_id: message.get(Tag::TARGET_COMP_ID)?,
            sequence: message.get_uint(Tag::MSG_SEQ_NUM).ok()??,
        })
    }
}
