use crate::tags;
use refix_message::RawMessage;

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
        let sequence = message.get_int(tags::MSG_SEQ_NUM).ok()??;
        Some(Self {
            msg_type: message
                .get(tags::MSG_TYPE)
                .filter(|value| !value.is_empty())?,
            sender_comp_id: message.get(tags::SENDER_COMP_ID)?,
            target_comp_id: message.get(tags::TARGET_COMP_ID)?,
            sequence: u64::try_from(sequence).ok()?,
        })
    }
}
