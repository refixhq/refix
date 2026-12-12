use crate::RawMessage;
use std::borrow::Cow;

/// A message that a session can send.
///
/// The generated messages implement it for a message and for a reference to one, so both can be
/// handed to a session: a message by value gives its fields away, a reference lends them.
///
/// ```
/// use refix_message::{FieldWriter, Outbound, RawMessage, Tag};
/// use std::borrow::Cow;
///
/// struct Heartbeat(RawMessage);
///
/// impl Outbound<'static> for Heartbeat {
///     fn msg_type(&self) -> &'static str {
///         "0"
///     }
///
///     fn fields(self) -> Cow<'static, RawMessage> {
///         Cow::Owned(self.0)
///     }
/// }
///
/// let mut fields = FieldWriter::new();
/// fields.write_str(Tag(112), "TEST-1")?;
/// let heartbeat = Heartbeat(fields.finish());
///
/// assert_eq!(heartbeat.msg_type(), "0");
/// assert_eq!(heartbeat.fields().to_string(), "112=TEST-1");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Outbound<'a> {
    /// The value of MsgType (35).
    fn msg_type(&self) -> &'a str;

    /// The fields of the message.
    fn fields(self) -> Cow<'a, RawMessage>;
}
