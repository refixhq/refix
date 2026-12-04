use crate::{Effects, MonotonicTime, Now, SessionConfig};

/// One connection of a FIX session, from logon to logout.
///
/// A driver calls [`Connection::handle_deadline`] when [`Connection::deadline`] is reached, and
/// carries out the effects it returns.
#[derive(Debug)]
pub struct Connection {
    config: SessionConfig,
    next_outbound: u64,
    phase: Phase,
}

#[derive(Debug)]
enum Phase {
    LoggingOn {
        logon_sent: bool,
        deadline: MonotonicTime,
    },
    Ended,
}

impl Connection {
    /// Initiate a connection that this side opened.
    ///
    /// Its logon is due immediately, so its first deadline is `now`.
    pub fn initiate(config: SessionConfig, now: Now) -> Self {
        Self {
            config,
            next_outbound: 1,
            phase: Phase::LoggingOn {
                logon_sent: false,
                deadline: now.monotonic,
            },
        }
    }

    /// When the next call to [`Connection::handle_deadline`] is due.
    pub fn deadline(&self) -> MonotonicTime {
        match self.phase {
            Phase::LoggingOn { deadline, .. } => deadline,
            Phase::Ended => MonotonicTime::LAST,
        }
    }

    /// Does what is due at `now`.
    pub fn handle_deadline(&mut self, now: Now) -> Effects {
        todo!()
    }

    /// Whether this connection is over.
    pub fn has_ended(&self) -> bool {
        matches!(self.phase, Phase::Ended)
    }
}
