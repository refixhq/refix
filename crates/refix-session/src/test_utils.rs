use crate::{MonotonicTime, Now, SessionConfig};
use refix_message::{TimePrecision, UtcTimestamp};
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
