use crate::{RejectReason, tags};
use refix_message::{FieldWriter, RawMessage};

/// Whether a message of `msg_type` is for the application, not for the session.
pub(crate) fn is_application(msg_type: &[u8]) -> bool {
    !matches!(msg_type, b"0" | b"1" | b"2" | b"3" | b"4" | b"5" | b"A")
}

/// The Logon (35=A) message.
pub(crate) struct Logon {
    pub(crate) heartbeat_seconds: u32,
}

impl Logon {
    pub(crate) const MSG_TYPE: &str = "A";

    pub(crate) fn body(&self) -> RawMessage {
        let mut body = FieldWriter::new();
        body.write_int(tags::ENCRYPT_METHOD, 0);
        body.write_int(tags::HEART_BT_INT, i64::from(self.heartbeat_seconds));
        body.finish()
    }
}

/// The Reject (35=3) message.
pub(crate) struct Reject<'a> {
    pub(crate) ref_seq_num: u64,
    pub(crate) ref_msg_type: &'a [u8],
    pub(crate) reason: RejectReason,
}

impl Reject<'_> {
    pub(crate) const MSG_TYPE: &'static str = "3";

    pub(crate) fn body(&self) -> RawMessage {
        let (ref_tag_id, reason) = match self.reason {
            RejectReason::RequiredTagMissing(tag) => (tag, 1),
            RejectReason::IncorrectDataFormat(tag) => (tag, 6),
        };
        let mut body = FieldWriter::new();
        body.write_int(tags::REF_SEQ_NUM, self.ref_seq_num as i64);
        body.write_int(tags::REF_TAG_ID, i64::from(ref_tag_id.0));
        body.write(tags::REF_MSG_TYPE, self.ref_msg_type)
            .expect("a MsgType that was read has a value and no separator in it");
        body.write_int(tags::SESSION_REJECT_REASON, reason);
        body.finish()
    }
}

/// The ResendRequest (35=2) message.
pub(crate) struct ResendRequest {
    pub(crate) begin_seq_no: u64,
    pub(crate) end_seq_no: u64,
}

impl ResendRequest {
    pub(crate) const MSG_TYPE: &'static str = "2";

    /// Reads the request from `message`, or `None` when a field is missing or invalid.
    pub(crate) fn read(message: &RawMessage) -> Option<Self> {
        let begin_seq_no = message.get_int(tags::BEGIN_SEQ_NO).ok()??;
        let end_seq_no = message.get_int(tags::END_SEQ_NO).ok()??;
        Some(Self {
            begin_seq_no: u64::try_from(begin_seq_no).ok()?,
            end_seq_no: u64::try_from(end_seq_no).ok()?,
        })
    }
}

/// The SequenceReset (35=4) message that fills a gap.
pub(crate) struct GapFill {
    pub(crate) new_seq_no: u64,
}

impl GapFill {
    pub(crate) const MSG_TYPE: &'static str = "4";

    pub(crate) fn body(&self) -> RawMessage {
        let mut body = FieldWriter::new();
        body.write_bool(tags::GAP_FILL_FLAG, true);
        body.write_int(tags::NEW_SEQ_NO, self.new_seq_no as i64);
        body.finish()
    }
}
