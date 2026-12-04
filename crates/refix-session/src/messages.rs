use crate::tags;
use refix_message::{FieldWriter, RawMessage};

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
