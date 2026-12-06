use crate::tags;
use refix_message::RawMessage;

/// The header fields the session reads from every message it receives.
pub(crate) struct Header<'a> {
    pub(crate) msg_type: &'a [u8],
    pub(crate) sender_comp_id: &'a [u8],
    pub(crate) target_comp_id: &'a [u8],
}

impl<'a> Header<'a> {
    /// Reads the header of `message`, or `None` when a field is missing.
    pub(crate) fn read(message: &'a RawMessage) -> Option<Self> {
        Some(Self {
            msg_type: message.get(tags::MSG_TYPE)?,
            sender_comp_id: message.get(tags::SENDER_COMP_ID)?,
            target_comp_id: message.get(tags::TARGET_COMP_ID)?,
        })
    }
}
