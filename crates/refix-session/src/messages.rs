use crate::RejectReason;
use refix_message::{FieldWriter, RawMessage, Tag};

/// Whether a message of `msg_type` is for the application, not for the session.
pub(crate) fn is_application(msg_type: &[u8]) -> bool {
    !matches!(msg_type, b"0" | b"1" | b"2" | b"3" | b"4" | b"5" | b"A")
}

/// The Heartbeat (35=0) message.
pub(crate) struct Heartbeat<'a> {
    /// The TestReqID (112) of the TestRequest (35=1) that it answers.
    pub(crate) test_req_id: Option<&'a [u8]>,
}

impl Heartbeat<'_> {
    pub(crate) const MSG_TYPE: &'static str = "0";

    pub(crate) fn body(&self) -> RawMessage {
        let mut body = FieldWriter::new();
        if let Some(test_req_id) = self.test_req_id {
            body.write(Tag::TEST_REQ_ID, test_req_id)
                .expect("a TestReqID that was read with a value has no separator in it");
        }
        body.finish()
    }
}

/// The TestRequest (35=1) message.
pub(crate) struct TestRequest<'a> {
    pub(crate) test_req_id: &'a [u8],
}

impl<'a> TestRequest<'a> {
    pub(crate) const MSG_TYPE: &'static str = "1";

    /// Reads the request from `message`, or `None` when it has no TestReqID (112).
    pub(crate) fn read(message: &'a RawMessage) -> Option<Self> {
        let test_req_id = message.get(Tag::TEST_REQ_ID)?;
        Some(Self { test_req_id }).filter(|request| !request.test_req_id.is_empty())
    }
}

/// The Logon (35=A) message.
pub(crate) struct Logon {
    pub(crate) heartbeat_seconds: u32,
}

impl Logon {
    pub(crate) const MSG_TYPE: &str = "A";

    pub(crate) fn body(&self) -> RawMessage {
        let mut body = FieldWriter::new();
        body.write_int(Tag::ENCRYPT_METHOD, 0);
        body.write_int(Tag::HEART_BT_INT, i64::from(self.heartbeat_seconds));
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
        body.write_uint(Tag::REF_SEQ_NUM, self.ref_seq_num);
        body.write_int(Tag::REF_TAG_ID, i64::from(ref_tag_id.0));
        body.write(Tag::REF_MSG_TYPE, self.ref_msg_type)
            .expect("a MsgType that was read has a value and no separator in it");
        body.write_int(Tag::SESSION_REJECT_REASON, reason);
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
        Some(Self {
            begin_seq_no: message.get_uint(Tag::BEGIN_SEQ_NO).ok()??,
            end_seq_no: message.get_uint(Tag::END_SEQ_NO).ok()??,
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
        body.write_bool(Tag::GAP_FILL_FLAG, true);
        body.write_uint(Tag::NEW_SEQ_NO, self.new_seq_no);
        body.finish()
    }
}
