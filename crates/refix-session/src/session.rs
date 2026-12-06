use crate::connection::Connection;
use crate::{
    Effect, Effects, MonotonicTime, Now, RejectError, RejectReason, SendError, SessionConfig,
};
use refix_message::RawMessage;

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

    /// Handles the connection being lost.
    pub fn handle_disconnected(&mut self, now: Now) -> Effects {
        if let State::Connected(_) = &mut self.state {
            self.reconnect_later(now);
        }

        Effects::new()
    }

    /// Handles a message from the counterparty.
    pub fn handle_message(&mut self, message: RawMessage, now: Now) -> Effects {
        let State::Connected(connection) = &mut self.state else {
            return Effects::new();
        };

        let effects = connection.handle_message(message, now);
        if connection.has_ended() {
            self.reconnect_later(now);
        }

        effects
    }

    /// Handles bytes from the connection that don't form a valid message.
    pub fn handle_garbled(&mut self) -> Effects {
        Effects::new()
    }

    /// Sends a message from the application.
    ///
    /// `body` holds the fields after the header.
    pub fn send(
        &mut self,
        msg_type: &str,
        body: &RawMessage,
        now: Now,
    ) -> Result<Effects, SendError> {
        let State::Connected(connection) = &mut self.state else {
            return Err(SendError::NotLoggedOn);
        };

        connection.send_application(msg_type, body, now)
    }

    /// Rejects a message from the counterparty.
    ///
    /// `message` is the message as the session reported it.
    pub fn reject(
        &mut self,
        message: &RawMessage,
        reason: RejectReason,
        now: Now,
    ) -> Result<Effects, RejectError> {
        let State::Connected(connection) = &mut self.state else {
            return Err(RejectError::NotLoggedOn);
        };

        connection.reject(message, reason, now)
    }

    fn reconnect_later(&mut self, now: Now) {
        self.state = State::Disconnected {
            connect_at: now.monotonic + self.config.reconnect_interval,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Event;
    use crate::test_utils::{at, config, inbound};
    use refix_message::{FieldWriter, Tag};

    #[test]
    fn connects_as_soon_as_it_is_created() {
        let mut session = Session::initiator(config(), at(0));

        assert_eq!(session.deadline(), at(0).monotonic);
        assert!(matches!(
            effects(session.handle_deadline(at(0)))[..],
            [Effect::Connect]
        ));
        assert_eq!(session.deadline(), MonotonicTime::LAST);
    }

    #[test]
    fn sends_a_logon_once_connected() {
        let mut session = connecting();

        assert!(effects(session.handle_connected(at(1))).is_empty());

        assert_eq!(session.deadline(), at(1).monotonic);
        assert!(matches!(
            effects(session.handle_deadline(at(1)))[..],
            [Effect::Journal { sequence: 1, .. }, Effect::Transmit(_)]
        ));
    }

    #[test]
    fn connects_again_after_a_failed_connect() {
        let mut session = connecting();

        assert!(effects(session.handle_connect_failed(at(1))).is_empty());

        assert_eq!(session.deadline(), at(31).monotonic);
        assert!(effects(session.handle_deadline(at(30))).is_empty());
        assert!(matches!(
            effects(session.handle_deadline(at(31)))[..],
            [Effect::Connect]
        ));
    }

    #[test]
    fn connects_again_after_its_connection_ends() {
        let mut session = connecting();
        let _ = session.handle_connected(at(1));
        let _ = session.handle_deadline(at(1));

        assert!(matches!(
            effects(session.handle_deadline(at(11)))[..],
            [Effect::Disconnect]
        ));

        assert_eq!(session.deadline(), at(41).monotonic);
        assert!(matches!(
            effects(session.handle_deadline(at(41)))[..],
            [Effect::Connect]
        ));
    }

    #[test]
    fn connects_again_after_its_connection_is_lost() {
        let mut session = connecting();
        let _ = session.handle_connected(at(1));

        assert!(effects(session.handle_disconnected(at(2))).is_empty());

        assert_eq!(session.deadline(), at(32).monotonic);
        assert!(matches!(
            effects(session.handle_deadline(at(32)))[..],
            [Effect::Connect]
        ));
    }

    #[test]
    fn stays_connected_once_its_logon_is_answered() {
        let mut session = connecting();
        let _ = session.handle_connected(at(1));
        let _ = session.handle_deadline(at(1));

        let reported = effects(session.handle_message(inbound("A"), at(2)));

        assert!(matches!(reported[..], [Effect::Report(Event::LoggedOn)]));
        assert_eq!(session.deadline(), MonotonicTime::LAST);
    }

    #[test]
    fn refuses_to_send_while_disconnected() {
        let mut session = connecting();
        let body = FieldWriter::new().finish();

        let refused = session.send("D", &body, at(1));

        assert_eq!(refused.unwrap_err(), SendError::NotLoggedOn);
    }

    #[test]
    fn connects_again_after_its_logon_is_refused() {
        let mut session = connecting();
        let _ = session.handle_connected(at(1));
        let _ = session.handle_deadline(at(1));

        assert!(matches!(
            effects(session.handle_message(inbound("5"), at(2)))[..],
            [Effect::Disconnect]
        ));

        assert_eq!(session.deadline(), at(32).monotonic);
    }

    #[test]
    fn refuses_to_reject_while_disconnected() {
        let mut session = connecting();
        let reason = RejectReason::RequiredTagMissing(Tag(6));

        let refused = session.reject(&inbound("8"), reason, at(1));

        assert_eq!(refused.unwrap_err(), RejectError::NotLoggedOn);
    }

    fn connecting() -> Session {
        let mut session = Session::initiator(config(), at(0));
        let _ = session.handle_deadline(at(0));
        session
    }

    fn effects(effects: Effects) -> Vec<Effect> {
        effects.into_iter().collect()
    }
}
