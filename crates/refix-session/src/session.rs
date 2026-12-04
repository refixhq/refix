use crate::connection::Connection;
use crate::{Effects, MonotonicTime, Now, SessionConfig};

/// A FIX session.
///
/// The session survives reconnects.
///
/// A driver should call [`Session::handle_deadline`] when [`Session::deadline`] is reached,
/// and should carry out the effects it returns.
#[derive(Debug)]
pub struct Session {
    config: SessionConfig,
    state: State,
}

#[derive(Debug)]
enum State {
    Disconnected {
        connect_at: MonotonicTime,
    },
    Connecting,
    /// Holds the connection for as long as it lasts.
    Connected(Connection),
}

impl Session {
    /// A session that opens its own connections.
    ///
    /// Its first connection is due immediately, so its first deadline is `now`.
    pub fn initiator(config: SessionConfig, now: Now) -> Self {
        Self {
            config,
            state: State::Disconnected {
                connect_at: now.monotonic,
            },
        }
    }

    /// When the driver has to call [`Session::handle_deadline`] next.
    pub fn deadline(&self) -> MonotonicTime {
        match &self.state {
            State::Disconnected { connect_at } => *connect_at,
            State::Connecting => MonotonicTime::LAST,
            State::Connected(connection) => connection.deadline(),
        }
    }

    /// Handles what is due at `now`.
    pub fn handle_deadline(&mut self, now: Now) -> Effects {
        todo!()
    }

    /// Handles the connection being opened.
    pub fn handle_connected(&mut self, now: Now) -> Effects {
        todo!()
    }

    /// Handles a failure to open the connection.
    pub fn handle_connect_failed(&mut self, now: Now) -> Effects {
        todo!()
    }
}
