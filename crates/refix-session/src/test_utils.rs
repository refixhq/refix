use crate::{MonotonicTime, Now, SessionConfig, tags};
use refix_message::{FieldWriter, RawMessage, TimePrecision, UtcTimestamp, frame};
use std::time::Duration;

pub(crate) fn config() -> SessionConfig {
    SessionConfig::new("FIX.4.4", "BUY", "VENUE").unwrap()
}

/// The time `seconds` after 09:30:00.250123456 on 2 December 2026.
pub(crate) fn at(seconds: u64) -> Now {
    let elapsed = Duration::from_secs(seconds);
    Now {
        monotonic: MonotonicTime::from_nanos(1_000) + elapsed,
        utc: UtcTimestamp::new(
            1_796_203_800_250_123_456 + elapsed.as_nanos() as i64,
            TimePrecision::NANOS,
        ),
    }
}

/// A message of `msg_type` with an empty body, as the counterparty would send it.
pub(crate) fn inbound(msg_type: &str) -> RawMessage {
    inbound_with(msg_type, &FieldWriter::new().finish())
}

/// A message of `msg_type` with `body`, as the counterparty would send it.
pub(crate) fn inbound_with(msg_type: &str, body: &RawMessage) -> RawMessage {
    framed("VENUE", "BUY", msg_type, body)
}

/// A message of `msg_type` with an empty body, from `sender` to `target`.
pub(crate) fn inbound_between(sender: &str, target: &str, msg_type: &str) -> RawMessage {
    framed(sender, target, msg_type, &FieldWriter::new().finish())
}

fn framed(sender: &str, target: &str, msg_type: &str, body: &RawMessage) -> RawMessage {
    let mut header = FieldWriter::new();
    header.write_str(tags::SENDER_COMP_ID, sender).unwrap();
    header.write_str(tags::TARGET_COMP_ID, target).unwrap();
    header.write_int(tags::MSG_SEQ_NUM, 1);
    frame("FIX.4.4", msg_type, &header.finish(), body).unwrap()
}
