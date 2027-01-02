/// A FIX tag number, e.g. `Tag(35)` for MsgType.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Tag(pub u32);

impl Tag {
    /// Tag recorded for a run of bytes that could not be tokenised into a field.
    pub const MALFORMED: Tag = Tag(0);

    /// BeginString (8).
    pub const BEGIN_STRING: Tag = Tag(8);

    /// BodyLength (9).
    pub const BODY_LENGTH: Tag = Tag(9);

    /// CheckSum (10).
    pub const CHECK_SUM: Tag = Tag(10);

    /// MsgType (35).
    pub const MSG_TYPE: Tag = Tag(35);

    /// MsgSeqNum (34).
    pub const MSG_SEQ_NUM: Tag = Tag(34);

    /// PossDupFlag (43).
    pub const POSS_DUP_FLAG: Tag = Tag(43);

    /// SenderCompID (49).
    pub const SENDER_COMP_ID: Tag = Tag(49);

    /// SendingTime (52).
    pub const SENDING_TIME: Tag = Tag(52);

    /// TargetCompID (56).
    pub const TARGET_COMP_ID: Tag = Tag(56);

    /// SecureDataLen (90).
    pub const SECURE_DATA_LEN: Tag = Tag(90);

    /// SecureData (91).
    pub const SECURE_DATA: Tag = Tag(91);

    /// OrigSendingTime (122).
    pub const ORIG_SENDING_TIME: Tag = Tag(122);

    /// LastMsgSeqNumProcessed (369).
    pub const LAST_MSG_SEQ_NUM_PROCESSED: Tag = Tag(369);

    /// BeginSeqNo (7).
    pub const BEGIN_SEQ_NO: Tag = Tag(7);

    /// EndSeqNo (16).
    pub const END_SEQ_NO: Tag = Tag(16);

    /// NewSeqNo (36).
    pub const NEW_SEQ_NO: Tag = Tag(36);

    /// RefSeqNum (45).
    pub const REF_SEQ_NUM: Tag = Tag(45);

    /// EncryptMethod (98).
    pub const ENCRYPT_METHOD: Tag = Tag(98);

    /// HeartBtInt (108).
    pub const HEART_BT_INT: Tag = Tag(108);

    /// TestReqID (112).
    pub const TEST_REQ_ID: Tag = Tag(112);

    /// GapFillFlag (123).
    pub const GAP_FILL_FLAG: Tag = Tag(123);

    /// RefTagID (371).
    pub const REF_TAG_ID: Tag = Tag(371);

    /// RefMsgType (372).
    pub const REF_MSG_TYPE: Tag = Tag(372);

    /// SessionRejectReason (373).
    pub const SESSION_REJECT_REASON: Tag = Tag(373);

    /// Whether this is a field that framing writes.
    pub const fn is_framing(self) -> bool {
        matches!(
            self,
            Self::BEGIN_STRING | Self::BODY_LENGTH | Self::CHECK_SUM | Self::MSG_TYPE
        )
    }

    /// Whether this is a field that a session writes, which is the same in every version of FIX.
    pub const fn is_session(self) -> bool {
        matches!(
            self,
            Self::MSG_SEQ_NUM
                | Self::POSS_DUP_FLAG
                | Self::SENDER_COMP_ID
                | Self::SENDING_TIME
                | Self::TARGET_COMP_ID
                | Self::SECURE_DATA_LEN
                | Self::SECURE_DATA
                | Self::ORIG_SENDING_TIME
                | Self::LAST_MSG_SEQ_NUM_PROCESSED
        )
    }
}

impl std::fmt::Display for Tag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_as_the_bare_number() {
        assert_eq!(Tag(35).to_string(), "35");
    }

    #[test]
    fn tells_the_framing_fields() {
        let framing: Vec<Tag> = (1..=400).map(Tag).filter(|tag| tag.is_framing()).collect();

        assert_eq!(
            framing,
            [
                Tag::BEGIN_STRING,
                Tag::BODY_LENGTH,
                Tag::CHECK_SUM,
                Tag::MSG_TYPE
            ]
        );
    }

    #[test]
    fn tells_the_session_fields() {
        let session: Vec<Tag> = (1..=400).map(Tag).filter(|tag| tag.is_session()).collect();

        assert_eq!(
            session,
            [
                Tag::MSG_SEQ_NUM,
                Tag::POSS_DUP_FLAG,
                Tag::SENDER_COMP_ID,
                Tag::SENDING_TIME,
                Tag::TARGET_COMP_ID,
                Tag::SECURE_DATA_LEN,
                Tag::SECURE_DATA,
                Tag::ORIG_SENDING_TIME,
                Tag::LAST_MSG_SEQ_NUM_PROCESSED,
            ]
        );
    }
}
