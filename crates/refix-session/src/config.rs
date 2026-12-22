use refix_message::{FieldWriter, RawMessage, Tag, TimePrecision, WriteError};
use std::time::Duration;

/// What a session knows about itself and its counterparty.
///
/// BeginString and the two CompIDs are given to [`SessionConfig::new`].
/// Every other setting has a default and a method that changes it.
#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub(crate) begin_string: String,
    pub(crate) sender_comp_id: String,
    pub(crate) target_comp_id: String,
    pub(crate) heartbeat_seconds: u32,
    pub(crate) logon_timeout: Duration,
    pub(crate) reconnect_interval: Duration,
    pub(crate) sending_time_precision: TimePrecision,
    /// The fields that [`SessionConfig::with_header_field`] added.
    pub(crate) header_fields: RawMessage,
}

impl SessionConfig {
    /// The settings of a session between this side, `sender_comp_id`, and `target_comp_id`.
    ///
    /// It is an error for a value to be empty or to hold the field separator.
    pub fn new(
        begin_string: &str,
        sender_comp_id: &str,
        target_comp_id: &str,
    ) -> Result<Self, WriteError> {
        // Writing a value is how refix-message checks it.
        let mut checked = FieldWriter::new();
        checked.write_str(Tag::BEGIN_STRING, begin_string)?;
        checked.write_str(Tag::SENDER_COMP_ID, sender_comp_id)?;
        checked.write_str(Tag::TARGET_COMP_ID, target_comp_id)?;
        Ok(Self {
            begin_string: begin_string.to_owned(),
            sender_comp_id: sender_comp_id.to_owned(),
            target_comp_id: target_comp_id.to_owned(),
            heartbeat_seconds: 30,
            logon_timeout: Duration::from_secs(10),
            reconnect_interval: Duration::from_secs(30),
            sending_time_precision: TimePrecision::MILLIS,
            header_fields: FieldWriter::new().finish(),
        })
    }

    /// The seconds between heartbeats that the logon asks for.
    ///
    /// The default is 30.
    pub fn with_heartbeat_seconds(self, seconds: u32) -> Self {
        Self {
            heartbeat_seconds: seconds,
            ..self
        }
    }

    /// How long the counterparty has to answer a logon.
    ///
    /// The default is 10 seconds.
    pub fn with_logon_timeout(self, timeout: Duration) -> Self {
        Self {
            logon_timeout: timeout,
            ..self
        }
    }

    /// How long the session waits before it connects again.
    ///
    /// The default is 30 seconds.
    pub fn with_reconnect_interval(self, interval: Duration) -> Self {
        Self {
            reconnect_interval: interval,
            ..self
        }
    }

    /// The precision SendingTime (52) is written to.
    ///
    /// The default is milliseconds.
    pub fn with_sending_time_precision(self, precision: TimePrecision) -> Self {
        Self {
            sending_time_precision: precision,
            ..self
        }
    }

    /// Adds a header field that every message of the session holds, such as SenderSubID (50).
    pub fn with_header_field(self, tag: Tag, value: &str) -> Result<Self, WriteError> {
        if tag.is_framing() {
            return Err(WriteError::ReservedTag { tag });
        }
        if tag.is_session() {
            return Err(WriteError::SessionTag { tag });
        }
        let mut header_fields = FieldWriter::new();
        header_fields.copy_fields(self.header_fields.scope())?;
        header_fields.write_str(tag, value)?;
        Ok(Self {
            header_fields: header_fields.finish(),
            ..self
        })
    }

    /// Whether `tag` is one of the header fields that every message of the session holds.
    pub(crate) fn has_header_field(&self, tag: Tag) -> bool {
        let mut header_fields = self.header_fields.scope().fields();
        header_fields.any(|field| field.tag() == tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::config;

    #[test]
    fn refuses_a_value_that_cannot_be_written() {
        let empty = SessionConfig::new("FIX.4.4", "", "VENUE").unwrap_err();
        let separator = SessionConfig::new("FIX.4.4", "BUY", "VEN\x01UE").unwrap_err();
        let begin_string = SessionConfig::new("", "BUY", "VENUE").unwrap_err();

        assert_eq!(
            empty,
            WriteError::EmptyValue {
                tag: Tag::SENDER_COMP_ID
            }
        );
        assert_eq!(
            separator,
            WriteError::SeparatorInValue {
                tag: Tag::TARGET_COMP_ID
            }
        );
        assert_eq!(
            begin_string,
            WriteError::EmptyValue {
                tag: Tag::BEGIN_STRING
            }
        );
    }

    #[test]
    fn refuses_a_header_field_that_framing_or_a_session_writes() {
        let with = |tag| config().with_header_field(tag, "1").unwrap_err();

        assert_eq!(
            with(Tag::MSG_TYPE),
            WriteError::ReservedTag { tag: Tag::MSG_TYPE }
        );
        assert_eq!(
            with(Tag::MSG_SEQ_NUM),
            WriteError::SessionTag {
                tag: Tag::MSG_SEQ_NUM
            }
        );
    }

    #[test]
    fn refuses_an_empty_header_field() {
        let refused = config().with_header_field(Tag(50), "").unwrap_err();

        assert_eq!(refused, WriteError::EmptyValue { tag: Tag(50) });
    }
}
