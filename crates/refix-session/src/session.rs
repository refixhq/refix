use crate::connection::Connection;
use crate::{Effect, Effects, MonotonicTime, Now, SessionConfig};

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
        match &mut self.state {
            State::Disconnected { connect_at } if now.monotonic < *connect_at => {
                // it's not time to reconnect yet, we have nothing to do
                Effects::new()
            }
            State::Disconnected { .. } => {
                self.state = State::Connecting;
                let mut effects = Effects::new();
                effects.push(Effect::Connect);
                effects
            }
            State::Connecting => {
                // we are already connecting, we have nothing to do
                Effects::new()
            }
            State::Connected(connection) => {
                let effects = connection.handle_deadline(now);
                if connection.has_ended() {
                    self.reconnect_later(now);
                }

                effects
            }
        }
    }

    /// Handles the connection being opened.
    pub fn handle_connected(&mut self, now: Now) -> Effects {
        self.state = State::Connected(Connection::initiate(self.config.clone(), now));
        Effects::new()
    }

    /// Handles a failure to open the connection.
    pub fn handle_connect_failed(&mut self, now: Now) -> Effects {
        self.reconnect_later(now);
        Effects::new()
    }

    fn reconnect_later(&mut self, now: Now) {
        self.state = State::Disconnected {
            connect_at: now.monotonic + self.config.reconnect_interval,
        }
    }
}
