use crate::fields::keyword_utc_timestamp;
use crate::values;
use pyo3::{Bound, PyAny, PyResult, pyclass, pymethods};
use refix_message::{SessionFields as CoreSessionFields, Tag, UtcTimestamp};

/// The fields that a session writes in a message.
///
/// `sending_time` and `orig_sending_time` take a `datetime` with a time zone,
/// written to the millisecond, or a `values.UtcTimestamp`. PossDupFlag (43) is
/// written with `orig_sending_time`.
#[pyclass(frozen, module = "refix._core")]
pub(crate) struct SessionFields {
    /// SenderCompID (49).
    #[pyo3(get)]
    sender_comp_id: String,
    /// TargetCompID (56).
    #[pyo3(get)]
    target_comp_id: String,
    /// MsgSeqNum (34).
    #[pyo3(get)]
    msg_seq_num: u64,
    /// SendingTime (52).
    sending_time: UtcTimestamp,
    /// OrigSendingTime (122).
    orig_sending_time: Option<UtcTimestamp>,
    /// LastMsgSeqNumProcessed (369).
    #[pyo3(get)]
    last_msg_seq_num_processed: Option<u64>,
}

impl SessionFields {
    /// The fields as `frame` takes them.
    pub(crate) fn core(&self) -> CoreSessionFields<'_> {
        CoreSessionFields {
            sender_comp_id: &self.sender_comp_id,
            target_comp_id: &self.target_comp_id,
            msg_seq_num: self.msg_seq_num,
            sending_time: self.sending_time,
            orig_sending_time: self.orig_sending_time,
            last_msg_seq_num_processed: self.last_msg_seq_num_processed,
        }
    }
}

#[pymethods]
impl SessionFields {
    #[new]
    #[pyo3(signature = (
        *,
        sender_comp_id,
        target_comp_id,
        msg_seq_num,
        sending_time,
        orig_sending_time = None,
        last_msg_seq_num_processed = None,
    ))]
    fn new(
        sender_comp_id: String,
        target_comp_id: String,
        msg_seq_num: u64,
        sending_time: &Bound<'_, PyAny>,
        orig_sending_time: Option<&Bound<'_, PyAny>>,
        last_msg_seq_num_processed: Option<u64>,
    ) -> PyResult<Self> {
        let sending_time = keyword_utc_timestamp(sending_time)
            .map_err(|refused| refused.by_keyword("sending_time", Some(Tag::SENDING_TIME.0)))?;
        let orig_sending_time = orig_sending_time
            .map(keyword_utc_timestamp)
            .transpose()
            .map_err(|refused| {
                refused.by_keyword("orig_sending_time", Some(Tag::ORIG_SENDING_TIME.0))
            })?;
        Ok(Self {
            sender_comp_id,
            target_comp_id,
            msg_seq_num,
            sending_time,
            orig_sending_time,
            last_msg_seq_num_processed,
        })
    }

    /// SendingTime (52).
    #[getter]
    fn sending_time(&self) -> values::UtcTimestamp {
        self.sending_time.into()
    }

    /// OrigSendingTime (122), for a message that is sent again.
    #[getter]
    fn orig_sending_time(&self) -> Option<values::UtcTimestamp> {
        self.orig_sending_time.map(Into::into)
    }
}
