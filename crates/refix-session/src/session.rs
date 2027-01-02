use crate::connection::Connection;
use crate::{
    Effect, Effects, MonotonicTime, Now, RejectError, RejectReason, SendError, SessionConfig,
};
use refix_message::{FieldWriter, Outbound, RawMessage, Tag, WriteError};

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
    Connected(Box<Connection>),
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
        let connection = Connection::initiate(self.config.clone(), now);
        self.state = State::Connected(Box::new(connection));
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
    /// It is an error for `message` to hold a field that the session writes. In a received message,
    /// the session replaces those fields.
    pub fn send<'a>(&mut self, message: impl Outbound<'a>, now: Now) -> Result<Effects, SendError> {
        let State::Connected(connection) = &mut self.state else {
            return Err(SendError::NotLoggedOn);
        };
        let msg_type = message.msg_type();
        let fields = message.fields();
        if was_read(&fields) {
            let own = own_fields(&fields, &self.config)?;
            return connection.send_application(msg_type, &own, now);
        }

        connection.send_application(msg_type, &fields, now)
    }

    /// Sends a message of `msg_type` with `fields` from the application.
    ///
    /// It is an error for `fields` to hold a field that framing or the session writes.
    pub fn send_raw(
        &mut self,
        msg_type: &str,
        fields: RawMessage,
        now: Now,
    ) -> Result<Effects, SendError> {
        let State::Connected(connection) = &mut self.state else {
            return Err(SendError::NotLoggedOn);
        };

        connection.send_application(msg_type, &fields, now)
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

/// Whether `message` is a whole message as it was read, which starts with BeginString (8).
fn was_read(message: &RawMessage) -> bool {
    let first = message.scope().fields().next();
    first.is_some_and(|field| field.tag() == Tag::BEGIN_STRING)
}

/// The fields of `message` that neither framing nor a session with `config` writes.
fn own_fields(message: &RawMessage, config: &SessionConfig) -> Result<RawMessage, WriteError> {
    let mut fields = FieldWriter::new();
    for field in message.scope().fields() {
        let tag = field.tag();
        if !tag.is_framing() && !tag.is_session() && !config.has_header_field(tag) {
            fields.copy_field(field)?;
        }
    }
    Ok(fields.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Event;
    use crate::test_utils::{Typed, at, config, inbound, inbound_with};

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
        // The next thing due is a heartbeat, 30 seconds after the logon was sent.
        assert_eq!(session.deadline(), at(31).monotonic);
    }

    #[test]
    fn refuses_to_send_while_disconnected() {
        let mut session = connecting();

        let typed = session.send(Typed("D", order()), at(1));
        let raw = session.send_raw("D", order(), at(1));

        assert_eq!(typed.unwrap_err(), SendError::NotLoggedOn);
        assert_eq!(raw.unwrap_err(), SendError::NotLoggedOn);
    }

    #[test]
    fn sends_a_message_by_value_by_reference_and_by_its_fields() {
        let mut session = logged_on();
        let order = Typed("D", order());

        let lent = transmitted(session.send(&order, at(3)));
        let raw = transmitted(session.send_raw("D", order.1.clone(), at(3)));
        let given = transmitted(session.send(order, at(3)));

        let sent = |sequence: u32, check_sum: &str| {
            format!(
                "8=FIX.4.4|9=62|35=D|49=BUY|56=VENUE|34={sequence}|52=20261202-09:30:03.250|\
                 11=ORDER-1|10={check_sum}|"
            )
        };
        assert_eq!(lent, sent(2, "203"));
        assert_eq!(raw, sent(3, "204"));
        assert_eq!(given, sent(4, "205"));
    }

    #[test]
    fn sends_on_a_message_that_was_read_without_the_session_fields() {
        let mut session = logged_on();
        let mut body = FieldWriter::new();
        body.write_str(Tag(115), "CLIENT-7").unwrap();
        body.write_str(Tag(11), "ORDER-1").unwrap();
        let read = Typed("D", inbound_with("D", &body.finish()));

        let sent = transmitted(session.send(&read, at(3)));

        assert_eq!(
            sent,
            "8=FIX.4.4|9=75|35=D|49=BUY|56=VENUE|34=2|52=20261202-09:30:03.250|\
             115=CLIENT-7|11=ORDER-1|10=199|"
        );
    }

    #[test]
    fn refuses_a_session_field_in_a_message_that_was_not_read() {
        let mut session = logged_on();
        let mut fields = FieldWriter::new();
        fields.write_str(Tag(11), "ORDER-1").unwrap();
        fields.write_uint(Tag::MSG_SEQ_NUM, 7);
        let order = Typed("D", fields.finish());

        let refused = session.send(&order, at(3));

        let session_tag = WriteError::SessionTag {
            tag: Tag::MSG_SEQ_NUM,
        };
        assert_eq!(refused.unwrap_err(), SendError::Write(session_tag));
    }

    #[test]
    fn refuses_a_header_field_of_the_configuration_in_a_message() {
        let mut session = logged_on_with(config().with_header_field(Tag(50), "DESK-1").unwrap());

        let refused = session.send_raw("D", sender_sub_id("DESK-2"), at(3));

        let session_tag = WriteError::SessionTag { tag: Tag(50) };
        assert_eq!(refused.unwrap_err(), SendError::Write(session_tag));
    }

    #[test]
    fn replaces_a_header_field_of_the_configuration_in_a_message_that_was_read() {
        let mut session = logged_on_with(config().with_header_field(Tag(50), "DESK-1").unwrap());
        let read = Typed("D", inbound_with("D", &sender_sub_id("DESK-2")));

        let sent = transmitted(session.send(&read, at(3)));

        assert!(sent.contains("|50=DESK-1|10="), "{sent}");
        assert!(!sent.contains("DESK-2"), "{sent}");
    }

    #[test]
    fn refuses_the_fields_of_a_message_that_was_read_as_raw_fields() {
        let mut session = logged_on();

        let refused = session.send_raw("D", inbound("D"), at(3));

        let reserved = WriteError::ReservedTag {
            tag: Tag::BEGIN_STRING,
        };
        assert_eq!(refused.unwrap_err(), SendError::Write(reserved));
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
        connecting_with(config())
    }

    fn connecting_with(config: SessionConfig) -> Session {
        let mut session = Session::initiator(config, at(0));
        let _ = session.handle_deadline(at(0));
        session
    }

    /// The fields of a message that holds only SenderSubID (50).
    fn sender_sub_id(value: &str) -> RawMessage {
        let mut fields = FieldWriter::new();
        fields.write_str(Tag(50), value).unwrap();
        fields.finish()
    }

    fn logged_on() -> Session {
        logged_on_with(config())
    }

    fn logged_on_with(config: SessionConfig) -> Session {
        let mut session = connecting_with(config);
        let _ = session.handle_connected(at(1));
        let _ = session.handle_deadline(at(1));
        let _ = session.handle_message(inbound("A"), at(2));
        session
    }

    /// The fields of an order.
    fn order() -> RawMessage {
        let mut fields = FieldWriter::new();
        fields.write_str(Tag(11), "ORDER-1").unwrap();
        fields.finish()
    }

    fn effects(effects: Effects) -> Vec<Effect> {
        effects.into_iter().collect()
    }

    /// The one message that `sent` transmits, with `|` for the separator.
    fn transmitted(sent: Result<Effects, SendError>) -> String {
        let effects = effects(sent.unwrap());
        let [Effect::Journal { .. }, Effect::Transmit(bytes)] = &effects[..] else {
            panic!("{effects:?}");
        };
        String::from_utf8_lossy(bytes).replace('\x01', "|")
    }
}
