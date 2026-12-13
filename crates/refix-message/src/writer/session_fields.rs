use super::{FieldWriter, WriteError};
use crate::{Tag, UtcTimestamp};

/// The fields that a session writes in a message.
///
/// [`frame`](crate::frame) writes them after MsgType (35).
#[derive(Clone, Copy, Debug)]
pub struct SessionFields<'a> {
    /// SenderCompID (49).
    pub sender_comp_id: &'a str,
    /// TargetCompID (56).
    pub target_comp_id: &'a str,
    /// MsgSeqNum (34).
    pub msg_seq_num: u64,
    /// SendingTime (52).
    pub sending_time: UtcTimestamp,
    /// OrigSendingTime (122), for a message that is sent again. PossDupFlag (43) is written
    /// with it.
    pub orig_sending_time: Option<UtcTimestamp>,
    /// LastMsgSeqNumProcessed (369).
    pub last_msg_seq_num_processed: Option<u64>,
}

impl SessionFields<'_> {
    /// Writes the fields to `writer`.
    ///
    /// The two CompIDs are checked as [`FieldWriter::write_str`] checks a value.
    pub(super) fn write(&self, writer: &mut FieldWriter) -> Result<(), WriteError> {
        writer.write_str(Tag::SENDER_COMP_ID, self.sender_comp_id)?;
        writer.write_str(Tag::TARGET_COMP_ID, self.target_comp_id)?;
        writer.write_uint(Tag::MSG_SEQ_NUM, self.msg_seq_num);
        if self.orig_sending_time.is_some() {
            writer.write_bool(Tag::POSS_DUP_FLAG, true);
        }
        writer.write_utc_timestamp(Tag::SENDING_TIME, self.sending_time);
        if let Some(orig_sending_time) = self.orig_sending_time {
            writer.write_utc_timestamp(Tag::ORIG_SENDING_TIME, orig_sending_time);
        }
        if let Some(last_processed) = self.last_msg_seq_num_processed {
            writer.write_uint(Tag::LAST_MSG_SEQ_NUM_PROCESSED, last_processed);
        }
        Ok(())
    }
}
