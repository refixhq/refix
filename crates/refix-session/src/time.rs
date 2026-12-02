use refix_message::UtcTimestamp;
use std::ops::Add;
use std::time::Duration;

/// The time of a call into the session, read from both clocks.
///
/// Deadlines are counted on the monotonic clock.
/// The UTC time goes into the messages the session writes.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub monotonic: MonotonicTime,
    pub utc: UtcTimestamp,
}

/// A reading of a clock that never goes backwards.
///
/// The driver chooses where the clock starts.
/// Only the time between two readings means anything.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MonotonicTime {
    nanos: u64,
}

impl MonotonicTime {
    /// The last reading the clock has.
    pub(crate) const LAST: Self = Self { nanos: u64::MAX };

    /// The reading `nanos` nanoseconds after the clock started.
    pub const fn from_nanos(nanos: u64) -> Self {
        Self { nanos }
    }

    /// Nanoseconds since the clock started.
    pub const fn nanos(&self) -> u64 {
        self.nanos
    }
}

impl Add<Duration> for MonotonicTime {
    type Output = Self;

    /// The reading `duration` later.
    ///
    /// A result past the end of the clock is the last reading the clock has.
    fn add(self, duration: Duration) -> Self {
        let nanos = u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX);
        Self {
            nanos: self.nanos.saturating_add(nanos),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_reading_is_greater() {
        let now = MonotonicTime::from_nanos(1_000);

        let deadline = now + Duration::from_secs(30);

        assert_eq!(deadline.nanos(), 30_000_001_000);
        assert!(deadline > now);
    }

    #[test]
    fn adding_past_the_end_stops_at_the_last_reading() {
        let now = MonotonicTime::from_nanos(u64::MAX - 1);

        assert_eq!((now + Duration::from_secs(1)).nanos(), u64::MAX);
        assert_eq!((now + Duration::MAX).nanos(), u64::MAX);
    }
}
