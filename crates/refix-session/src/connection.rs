use crate::header::Header;
use crate::messages::{self, GapFill, Heartbeat, Logon, Reject, ResendRequest, TestRequest};
use crate::{
    Effect, Effects, Event, MonotonicTime, Now, RejectError, RejectReason, SendError, SessionConfig,
};
use bytes::Bytes;
use refix_message::{
    FieldWriter, Outbound, RawMessage, SessionFields, Tag, WriteError, frame, frame_raw,
};
use std::borrow::Cow;
use std::time::Duration;

/// One connection of a FIX session, from logon to logout.
///
/// A driver calls [`Connection::handle_deadline`] when [`Connection::deadline`] is reached, and
/// carries out the effects it returns.
#[derive(Debug)]
pub struct Connection {
    config: SessionConfig,
    next_outbound: u64,
    phase: Phase,
    /// When this side last gave the driver a message to send.
    last_sent_at: MonotonicTime,
    /// Every message sent, in order: the message with sequence number 1 is first.
    // TODO: belongs with the sequence numbers once they outlive a connection
    sent: Vec<RawMessage>,
}

#[derive(Debug)]
enum Phase {
    LoggingOn {
        logon_sent: bool,
        deadline: MonotonicTime,
    },
    LoggedOn,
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
            last_sent_at: now.monotonic,
            sent: Vec::new(),
        }
    }

    /// When the next call to [`Connection::handle_deadline`] is due.
    pub fn deadline(&self) -> MonotonicTime {
        match self.phase {
            Phase::LoggingOn { deadline, .. } => deadline,
            Phase::LoggedOn => self.heartbeat_due_at(),
            Phase::Ended => MonotonicTime::LAST,
        }
    }

    /// Does what is due at `now`.
    pub fn handle_deadline(&mut self, now: Now) -> Effects {
        let mut effects = Effects::new();
        match self.phase {
            Phase::LoggingOn { deadline, .. } if now.monotonic < deadline => {}
            Phase::LoggingOn {
                logon_sent: false, ..
            } => {
                let logon = Logon {
                    heartbeat_seconds: self.config.heartbeat_seconds,
                };
                self.send(Logon::MSG_TYPE, &logon.body(), now, &mut effects)
                    .expect("the configuration was checked and the logon writes no framing field");
                self.phase = Phase::LoggingOn {
                    logon_sent: true,
                    deadline: now.monotonic + self.config.logon_timeout,
                };
            }
            Phase::LoggingOn {
                logon_sent: true, ..
            } => {
                effects.push(Effect::Disconnect);
                self.phase = Phase::Ended;
            }
            Phase::LoggedOn if now.monotonic >= self.heartbeat_due_at() => {
                let heartbeat = Heartbeat { test_req_id: None };
                self.send(Heartbeat::MSG_TYPE, &heartbeat.body(), now, &mut effects)
                    .expect("the configuration was checked and the heartbeat has no field");
            }
            Phase::LoggedOn | Phase::Ended => {}
        }

        effects
    }

    /// When the next heartbeat is due.
    ///
    /// It is due when this side has sent nothing for the heartbeat interval, and never when the
    /// interval is zero.
    fn heartbeat_due_at(&self) -> MonotonicTime {
        match self.config.heartbeat_seconds {
            0 => MonotonicTime::LAST,
            seconds => self.last_sent_at + Duration::from_secs(u64::from(seconds)),
        }
    }

    /// Handles a message from the counterparty.
    pub fn handle_message(&mut self, message: RawMessage, now: Now) -> Effects {
        let mut effects = Effects::new();
        let header = match Header::read(&message) {
            Some(header) if self.is_from_counterparty(&header) => header,
            _ => {
                effects.push(Effect::Disconnect);
                self.phase = Phase::Ended;
                return effects;
            }
        };
        let is_logon = header.msg_type == Logon::MSG_TYPE.as_bytes();
        let is_resend_request = header.msg_type == ResendRequest::MSG_TYPE.as_bytes();
        let is_test_request = header.msg_type == TestRequest::MSG_TYPE.as_bytes();
        let is_application = messages::is_application(header.msg_type);

        match self.phase {
            Phase::LoggingOn {
                logon_sent: true, ..
            } if is_logon => {
                self.phase = Phase::LoggedOn;
                effects.push(Effect::Report(Event::LoggedOn));
            }
            Phase::LoggingOn { .. } => {
                effects.push(Effect::Disconnect);
                self.phase = Phase::Ended;
            }
            Phase::LoggedOn if is_resend_request => match ResendRequest::read(&message) {
                Some(request) => self.resend(&request, now, &mut effects),
                None => {
                    effects.push(Effect::Disconnect);
                    self.phase = Phase::Ended;
                }
            },
            Phase::LoggedOn if is_test_request => {
                let (msg_type, body) = match TestRequest::read(&message) {
                    Some(request) => {
                        let test_req_id = Some(request.test_req_id);
                        (Heartbeat::MSG_TYPE, Heartbeat { test_req_id }.body())
                    }
                    None => {
                        let reject = Reject {
                            ref_seq_num: header.sequence,
                            ref_msg_type: header.msg_type,
                            reason: RejectReason::RequiredTagMissing(Tag::TEST_REQ_ID),
                        };
                        (Reject::MSG_TYPE, reject.body())
                    }
                };
                self.send(msg_type, &body, now, &mut effects)
                    .expect("the configuration was checked and the answer writes no framing field");
            }
            Phase::LoggedOn if is_application => {
                effects.push(Effect::Report(Event::Message(message)));
            }
            // TODO: other session-level messages are not handled after logon yet
            Phase::LoggedOn | Phase::Ended => {}
        }

        effects
    }

    /// Sends a message from the application.
    pub fn send_application(
        &mut self,
        msg_type: &str,
        body: &RawMessage,
        now: Now,
    ) -> Result<Effects, SendError> {
        let Phase::LoggedOn = self.phase else {
            return Err(SendError::NotLoggedOn);
        };
        let mut tags = body.scope().fields().map(|field| field.tag());
        if let Some(tag) = tags.find(|tag| self.config.has_header_field(*tag)) {
            return Err(WriteError::SessionTag { tag }.into());
        }
        let mut effects = Effects::new();
        self.send(msg_type, body, now, &mut effects)?;

        Ok(effects)
    }

    /// Rejects a message from the counterparty.
    pub fn reject(
        &mut self,
        message: &RawMessage,
        reason: RejectReason,
        now: Now,
    ) -> Result<Effects, RejectError> {
        let Phase::LoggedOn = self.phase else {
            return Err(RejectError::NotLoggedOn);
        };

        let header = Header::read(message).ok_or(RejectError::UnreadableHeader)?;
        let reject = Reject {
            ref_seq_num: header.sequence,
            ref_msg_type: header.msg_type,
            reason,
        };
        let mut effects = Effects::new();
        self.send(Reject::MSG_TYPE, &reject.body(), now, &mut effects)
            .expect("the configuration was checked and the reject writes no framing field");

        Ok(effects)
    }

    /// Whether the CompIDs of `header` are those of a message from the counterparty to this side.
    fn is_from_counterparty(&self, header: &Header) -> bool {
        header.sender_comp_id == self.config.target_comp_id.as_bytes()
            && header.target_comp_id == self.config.sender_comp_id.as_bytes()
    }

    /// Whether this connection is over.
    pub fn has_ended(&self) -> bool {
        matches!(self.phase, Phase::Ended)
    }

    fn send(
        &mut self,
        msg_type: &str,
        body: &RawMessage,
        now: Now,
        effects: &mut Effects,
    ) -> Result<(), WriteError> {
        let sequence = self.next_outbound;
        let message = self.framed(msg_type, body, sequence, now)?;
        let bytes = message.bytes().clone();
        effects.push(Effect::Journal {
            sequence,
            bytes: bytes.clone(),
        });
        self.transmit(bytes, now, effects);
        self.sent.push(message);
        self.next_outbound += 1;

        Ok(())
    }

    /// Adds the effect that writes `bytes` to the connection, and notes the time.
    fn transmit(&mut self, bytes: Bytes, now: Now, effects: &mut Effects) {
        effects.push(Effect::Transmit(bytes));
        self.last_sent_at = now.monotonic;
    }

    fn framed(
        &self,
        msg_type: &str,
        body: &RawMessage,
        sequence: u64,
        now: Now,
    ) -> Result<RawMessage, WriteError> {
        let session_fields = SessionFields {
            sender_comp_id: &self.config.sender_comp_id,
            target_comp_id: &self.config.target_comp_id,
            msg_seq_num: sequence,
            sending_time: now.utc.with_precision(self.config.sending_time_precision),
            orig_sending_time: None,
            last_msg_seq_num_processed: None,
        };
        self.frame_with_header_fields(&session_fields, msg_type, body)
    }

    /// Frames `body` after `session_fields` and the header fields of the configuration.
    fn frame_with_header_fields(
        &self,
        session_fields: &SessionFields<'_>,
        msg_type: &str,
        body: &RawMessage,
    ) -> Result<RawMessage, WriteError> {
        let header_fields = self.config.header_fields.scope();
        let has_header_fields = header_fields.fields().next().is_some();
        let fields = if has_header_fields {
            let mut fields = FieldWriter::new();
            fields.copy_fields(header_fields)?;
            fields.copy_fields(body.scope())?;
            Cow::Owned(fields.finish())
        } else {
            Cow::Borrowed(body)
        };
        let message = RawOutbound {
            msg_type,
            fields: &fields,
        };
        frame(&self.config.begin_string, session_fields, message)
    }

    /// Answers `request` from the messages this connection sent.
    ///
    /// An application message is sent again. Any other message is skipped with a gap fill.
    fn resend(&mut self, request: &ResendRequest, now: Now, effects: &mut Effects) {
        let last = self.sent.len() as u64;
        let begin = request.begin_seq_no.max(1);
        let end = match request.end_seq_no {
            0 => last,
            end => end.min(last),
        };
        let mut gap_from = None;
        for sequence in begin..=end {
            let sent = &self.sent[sequence as usize - 1];
            match self.prepare_resend(sent, now) {
                Some(message) => {
                    if let Some(from) = gap_from.take() {
                        self.fill_gap(from, sequence, now, effects);
                    }
                    self.transmit(message.bytes().clone(), now, effects);
                }
                None => {
                    gap_from.get_or_insert(sequence);
                }
            }
        }
        if let Some(from) = gap_from {
            self.fill_gap(from, end + 1, now, effects);
        }
    }

    /// Prepares `sent` to be sent again, or gives `None` when it is to be skipped.
    ///
    /// The message is `sent` as it was, but for PossDupFlag, SendingTime and OrigSendingTime.
    fn prepare_resend(&self, sent: &RawMessage, now: Now) -> Option<RawMessage> {
        let msg_type = sent.get_str(Tag::MSG_TYPE).ok()??;
        if !messages::is_application(msg_type.as_bytes()) {
            return None;
        }
        let first_sent = sent.get(Tag::SENDING_TIME)?;
        let sending_time = now.utc.with_precision(self.config.sending_time_precision);
        let mut fields = FieldWriter::new();
        for field in sent.scope().fields() {
            match field.tag() {
                // Written by `frame_raw`.
                Tag::BEGIN_STRING | Tag::BODY_LENGTH | Tag::MSG_TYPE | Tag::CHECK_SUM => {}
                // Written with SendingTime.
                Tag::POSS_DUP_FLAG | Tag::ORIG_SENDING_TIME => {}
                Tag::SENDING_TIME => {
                    fields.write_bool(Tag::POSS_DUP_FLAG, true);
                    fields.write_utc_timestamp(Tag::SENDING_TIME, sending_time);
                    fields.write(Tag::ORIG_SENDING_TIME, first_sent).ok()?;
                }
                _ => fields.copy_field(field).ok()?,
            }
        }
        let nothing = FieldWriter::new().finish();
        frame_raw(
            &self.config.begin_string,
            msg_type,
            &fields.finish(),
            nothing,
        )
        .ok()
    }

    /// Tells the counterparty to skip the sequence numbers from `from` up to `new_seq_no`.
    fn fill_gap(&mut self, from: u64, new_seq_no: u64, now: Now, effects: &mut Effects) {
        let message = self
            .build_gap_fill(from, new_seq_no, now)
            .expect("the configuration was checked and the gap fill writes no framing field");
        self.transmit(message.bytes().clone(), now, effects);
    }

    /// Builds a gap fill, which takes the sequence number `from` that was used before.
    fn build_gap_fill(
        &self,
        from: u64,
        new_seq_no: u64,
        now: Now,
    ) -> Result<RawMessage, WriteError> {
        let sending_time = now.utc.with_precision(self.config.sending_time_precision);
        let session_fields = SessionFields {
            sender_comp_id: &self.config.sender_comp_id,
            target_comp_id: &self.config.target_comp_id,
            msg_seq_num: from,
            sending_time,
            orig_sending_time: Some(sending_time),
            last_msg_seq_num_processed: None,
        };
        let gap_fill = GapFill { new_seq_no }.body();
        self.frame_with_header_fields(&session_fields, GapFill::MSG_TYPE, &gap_fill)
    }
}

/// A message type and raw fields, framed as one message.
struct RawOutbound<'a> {
    /// The value of MsgType (35).
    msg_type: &'a str,
    /// The fields after the session's.
    fields: &'a RawMessage,
}

impl<'a> Outbound<'a> for RawOutbound<'a> {
    fn msg_type(&self) -> &'a str {
        self.msg_type
    }

    fn fields(self) -> Cow<'a, RawMessage> {
        Cow::Borrowed(self.fields)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::{at, config, inbound, inbound_between, inbound_with};
    use bytes::Bytes;
    use refix_message::{Dialect, ReadError, Tokenizer};

    #[test]
    fn sends_a_logon_when_first_due() {
        let mut connection = Connection::initiate(config(), at(0));

        let effects: Vec<Effect> = connection.handle_deadline(at(0)).into_iter().collect();

        let [
            Effect::Journal { sequence: 1, bytes },
            Effect::Transmit(sent),
        ] = &effects[..]
        else {
            panic!("{effects:?}");
        };
        assert_eq!(
            String::from_utf8_lossy(sent).replace('\x01', "|"),
            "8=FIX.4.4|9=63|35=A|49=BUY|56=VENUE|34=1|52=20261202-09:30:00.250|98=0|108=30|10=100|"
        );
        assert_eq!(bytes, sent);
        assert_eq!(connection.deadline(), at(10).monotonic);
    }

    #[test]
    fn has_no_effects_before_the_deadline() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));

        assert!(
            connection
                .handle_deadline(at(9))
                .into_iter()
                .next()
                .is_none()
        );
        assert_eq!(connection.deadline(), at(10).monotonic);
    }

    #[test]
    fn ends_when_the_logon_is_not_answered_in_time() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));

        let effects: Vec<Effect> = connection.handle_deadline(at(10)).into_iter().collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
        assert_eq!(connection.deadline(), MonotonicTime::LAST);
    }

    #[test]
    fn logs_on_when_the_logon_is_answered() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));

        let effects: Vec<Effect> = connection
            .handle_message(inbound("A"), at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Report(Event::LoggedOn)]));
        assert!(!connection.has_ended());
        assert!(
            connection
                .handle_deadline(at(10))
                .into_iter()
                .next()
                .is_none()
        );
    }

    #[test]
    fn sends_a_heartbeat_when_it_sent_nothing_for_the_interval() {
        let mut connection = logged_on();
        let _ = connection.send_application("D", &order(), at(5)).unwrap();

        assert_eq!(connection.deadline(), at(35).monotonic);
        assert!(
            connection
                .handle_deadline(at(34))
                .into_iter()
                .next()
                .is_none()
        );
        let effects: Vec<Effect> = connection.handle_deadline(at(35)).into_iter().collect();

        let [Effect::Journal { sequence: 3, .. }, Effect::Transmit(sent)] = &effects[..] else {
            panic!("{effects:?}");
        };
        assert_eq!(
            String::from_utf8_lossy(sent).replace('\x01', "|"),
            "8=FIX.4.4|9=51|35=0|49=BUY|56=VENUE|34=3|52=20261202-09:30:35.250|10=065|"
        );
        assert_eq!(connection.deadline(), at(65).monotonic);
    }

    #[test]
    fn a_message_sent_again_puts_off_the_heartbeat() {
        let mut connection = logged_on();
        let _ = connection.send_application("D", &order(), at(5)).unwrap();

        let _ = connection.handle_message(resend_request(2, 2), at(20));

        assert_eq!(connection.deadline(), at(50).monotonic);
    }

    #[test]
    fn sends_no_heartbeat_when_the_interval_is_zero() {
        let mut connection = Connection::initiate(config().with_heartbeat_seconds(0), at(0));
        let _ = connection.handle_deadline(at(0));
        let _ = connection.handle_message(inbound("A"), at(1));

        assert_eq!(connection.deadline(), MonotonicTime::LAST);
    }

    #[test]
    fn answers_a_test_request_with_a_heartbeat_that_holds_its_id() {
        let mut connection = logged_on();
        let mut request = FieldWriter::new();
        request
            .write_str(Tag::TEST_REQ_ID, "ARE-YOU-THERE")
            .unwrap();

        let effects = connection.handle_message(inbound_with("1", &request.finish()), at(5));

        assert_eq!(sent(effects), "35=0|34=2|112=ARE-YOU-THERE");
    }

    #[test]
    fn rejects_a_test_request_that_has_no_id() {
        let mut connection = logged_on();

        let effects = connection.handle_message(inbound("1"), at(5));

        assert_eq!(sent(effects), "35=3|34=2|45=1|371=112|372=1|373=1");
    }

    #[test]
    fn ends_when_the_logon_is_answered_with_another_message() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));

        let effects: Vec<Effect> = connection
            .handle_message(inbound("5"), at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn ends_when_a_message_arrives_before_the_logon_is_sent() {
        let mut connection = Connection::initiate(config(), at(0));

        let effects: Vec<Effect> = connection
            .handle_message(inbound("A"), at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn sends_an_application_message_once_logged_on() {
        let mut connection = logged_on();

        let effects: Vec<Effect> = connection
            .send_application("D", &order(), at(1))
            .unwrap()
            .into_iter()
            .collect();

        let [
            Effect::Journal { sequence: 2, bytes },
            Effect::Transmit(sent),
        ] = &effects[..]
        else {
            panic!("{effects:?}");
        };
        assert_eq!(
            String::from_utf8_lossy(sent).replace('\x01', "|"),
            "8=FIX.4.4|9=62|35=D|49=BUY|56=VENUE|34=2|52=20261202-09:30:01.250|11=ORDER-1|10=201|"
        );
        assert_eq!(bytes, sent);
    }

    #[test]
    fn writes_the_header_fields_of_the_configuration_in_every_message() {
        let config = config().with_header_field(Tag(50), "DESK-1").unwrap();
        let config = config.with_header_field(Tag(57), "EQUITY").unwrap();
        let mut connection = Connection::initiate(config, at(0));

        let wire = |effects: Effects| -> Vec<String> {
            let sent = effects.into_iter().filter_map(|effect| match effect {
                Effect::Transmit(bytes) => Some(bytes),
                _ => None,
            });
            sent.map(|bytes| String::from_utf8_lossy(&bytes).replace('\x01', "|"))
                .collect()
        };

        let logon = wire(connection.handle_deadline(at(0)));
        let _ = connection.handle_message(inbound("A"), at(0));
        let order = wire(connection.send_application("D", &order(), at(1)).unwrap());
        let resent = wire(connection.handle_message(resend_request(1, 0), at(5)));

        let after_session_fields = |message: &str| {
            let (_, rest) = message.split_once("|50=").unwrap();
            let (fields, _) = rest.rsplit_once("|10=").unwrap();
            format!("50={fields}")
        };
        assert_eq!(
            after_session_fields(&logon[0]),
            "50=DESK-1|57=EQUITY|98=0|108=30"
        );
        assert_eq!(
            after_session_fields(&order[0]),
            "50=DESK-1|57=EQUITY|11=ORDER-1"
        );
        assert_eq!(
            after_session_fields(&resent[0]),
            "50=DESK-1|57=EQUITY|123=Y|36=2"
        );
        assert_eq!(
            after_session_fields(&resent[1]),
            "50=DESK-1|57=EQUITY|11=ORDER-1"
        );
    }

    #[test]
    fn refuses_to_send_before_it_is_logged_on() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));

        let refused = connection.send_application("D", &order(), at(1));

        assert_eq!(refused.unwrap_err(), SendError::NotLoggedOn);
    }

    #[test]
    fn a_message_that_cannot_be_written_uses_no_sequence_number() {
        let mut connection = logged_on();
        let mut body = FieldWriter::new();
        body.write_str(Tag::MSG_TYPE, "D").unwrap();

        let refused = connection.send_application("D", &body.finish(), at(1));

        let reserved = WriteError::ReservedTag { tag: Tag::MSG_TYPE };
        assert_eq!(refused.unwrap_err(), SendError::Write(reserved));
        let effects: Vec<Effect> = connection
            .send_application("D", &order(), at(1))
            .unwrap()
            .into_iter()
            .collect();
        assert!(matches!(
            effects[..],
            [Effect::Journal { sequence: 2, .. }, Effect::Transmit(_)]
        ));
    }

    #[test]
    fn reports_an_application_message_once_logged_on() {
        let mut connection = logged_on();
        let report = inbound("8");

        let effects: Vec<Effect> = connection
            .handle_message(report.clone(), at(1))
            .into_iter()
            .collect();

        let [Effect::Report(Event::Message(message))] = &effects[..] else {
            panic!("{effects:?}");
        };
        assert_eq!(message.bytes(), report.bytes());
    }

    #[test]
    fn keeps_a_session_level_message_from_the_application() {
        let mut connection = logged_on();

        let effects = connection.handle_message(inbound("0"), at(1));

        assert!(effects.into_iter().next().is_none());
    }

    #[test]
    fn ends_when_a_message_is_from_another_sender() {
        let mut connection = logged_on();

        let effects: Vec<Effect> = connection
            .handle_message(inbound_between("OTHER", "BUY", "8"), at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn ends_when_a_message_is_for_another_target() {
        let mut connection = logged_on();

        let effects: Vec<Effect> = connection
            .handle_message(inbound_between("VENUE", "OTHER", "8"), at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn ends_when_a_header_field_is_missing() {
        let mut connection = logged_on();
        let mut header = FieldWriter::new();
        header.write_str(Tag::SENDER_COMP_ID, "VENUE").unwrap();
        let body = FieldWriter::new().finish();
        let message = frame_raw("FIX.4.4", "8", &header.finish(), body).unwrap();

        let effects: Vec<Effect> = connection
            .handle_message(message, at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn ends_when_the_msg_type_is_empty() {
        let mut connection = logged_on();
        let bytes = Bytes::from_static(
            b"8=FIX.4.4\x019=25\x0135=\x0149=VENUE\x0156=BUY\x0134=2\x0110=067\x01",
        );
        let message = Tokenizer::new(Dialect::new()).tokenize(bytes).unwrap();

        let effects: Vec<Effect> = connection
            .handle_message(message, at(1))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    #[test]
    fn rejects_a_message_for_a_missing_field() {
        let mut connection = logged_on();
        let reason = RejectReason::RequiredTagMissing(Tag(6));

        let effects: Vec<Effect> = connection
            .reject(&inbound("8"), reason, at(1))
            .unwrap()
            .into_iter()
            .collect();

        let [
            Effect::Journal { sequence: 2, bytes },
            Effect::Transmit(sent),
        ] = &effects[..]
        else {
            panic!("{effects:?}");
        };
        assert_eq!(
            String::from_utf8_lossy(sent).replace('\x01', "|"),
            "8=FIX.4.4|9=74|35=3|49=BUY|56=VENUE|34=2|52=20261202-09:30:01.250|\
             45=1|371=6|372=8|373=1|10=070|"
        );
        assert_eq!(bytes, sent);
    }

    #[test]
    fn rejects_a_message_for_an_invalid_value() {
        let mut connection = logged_on();
        let reason = RejectReason::from(ReadError::Invalid { tag: Tag(14) });

        let effects: Vec<Effect> = connection
            .reject(&inbound("8"), reason, at(1))
            .unwrap()
            .into_iter()
            .collect();

        let [_, Effect::Transmit(sent)] = &effects[..] else {
            panic!("{effects:?}");
        };
        let sent = String::from_utf8_lossy(sent).replace('\x01', "|");
        assert!(sent.contains("|45=1|371=14|372=8|373=6|"), "{sent}");
    }

    #[test]
    fn refuses_to_reject_before_it_is_logged_on() {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));
        let reason = RejectReason::RequiredTagMissing(Tag(6));

        let refused = connection.reject(&inbound("8"), reason, at(1));

        assert_eq!(refused.unwrap_err(), RejectError::NotLoggedOn);
    }

    #[test]
    fn refuses_to_reject_a_message_with_no_header() {
        let mut connection = logged_on();
        let reason = RejectReason::RequiredTagMissing(Tag(6));

        let refused = connection.reject(&order(), reason, at(1));

        assert_eq!(refused.unwrap_err(), RejectError::UnreadableHeader);
    }

    #[test]
    fn fills_the_gap_for_a_session_message() {
        let mut connection = logged_on();

        let sent = transmitted(connection.handle_message(resend_request(1, 0), at(5)));

        assert_eq!(
            sent,
            [
                "8=FIX.4.4|9=93|35=4|49=BUY|56=VENUE|34=1|43=Y|52=20261202-09:30:05.250|\
                 122=20261202-09:30:05.250|123=Y|36=2|10=067|"
            ]
        );
    }

    #[test]
    fn sends_an_application_message_again() {
        let mut connection = logged_on();
        let _ = connection.send_application("D", &order(), at(1));

        let sent = transmitted(connection.handle_message(resend_request(2, 2), at(5)));

        assert_eq!(
            sent,
            [
                "8=FIX.4.4|9=93|35=D|49=BUY|56=VENUE|34=2|43=Y|52=20261202-09:30:05.250|\
                 122=20261202-09:30:01.250|11=ORDER-1|10=196|"
            ]
        );
    }

    #[test]
    fn fills_each_gap_between_application_messages() {
        let mut connection = logged_on();
        let reason = RejectReason::RequiredTagMissing(Tag(6));
        let _ = connection.send_application("D", &order(), at(1));
        let _ = connection.reject(&inbound("8"), reason, at(2));
        let _ = connection.reject(&inbound("8"), reason, at(3));
        let _ = connection.send_application("D", &order(), at(4));

        let sent = transmitted(connection.handle_message(resend_request(1, 9), at(5)));

        let sent: Vec<String> = sent.iter().map(|message| summary(message)).collect();
        assert_eq!(
            sent,
            ["35=4 34=1 36=2", "35=D 34=2", "35=4 34=3 36=5", "35=D 34=5"]
        );
    }

    #[test]
    fn sends_a_data_field_that_holds_the_separator_again() {
        let mut connection = logged_on();
        let mut body = FieldWriter::new();
        body.write_data(Tag(95), Tag(96), b"a\x01b").unwrap();
        let _ = connection.send_application("D", &body.finish(), at(1));

        let sent = transmitted(connection.handle_message(resend_request(2, 0), at(5)));

        assert_eq!(
            sent,
            [
                "8=FIX.4.4|9=94|35=D|49=BUY|56=VENUE|34=2|43=Y|52=20261202-09:30:05.250|\
                 122=20261202-09:30:01.250|95=3|96=a|b|10=155|"
            ]
        );
    }

    #[test]
    fn ends_when_a_resend_request_cannot_be_read() {
        let mut connection = logged_on();

        let effects: Vec<Effect> = connection
            .handle_message(inbound("2"), at(5))
            .into_iter()
            .collect();

        assert!(matches!(effects[..], [Effect::Disconnect]));
        assert!(connection.has_ended());
    }

    /// A ResendRequest (35=2) from the counterparty.
    fn resend_request(begin_seq_no: i64, end_seq_no: i64) -> RawMessage {
        let mut body = FieldWriter::new();
        body.write_int(Tag::BEGIN_SEQ_NO, begin_seq_no);
        body.write_int(Tag::END_SEQ_NO, end_seq_no);
        inbound_with("2", &body.finish())
    }

    /// The messages `effects` transmits and nothing else, with a pipe for the separator.
    fn transmitted(effects: Effects) -> Vec<String> {
        effects
            .into_iter()
            .map(|effect| match effect {
                Effect::Transmit(bytes) => String::from_utf8_lossy(&bytes).replace('\x01', "|"),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    /// The type, sequence number and body of the one message that `effects` store and transmit.
    fn sent(effects: Effects) -> String {
        let effects: Vec<Effect> = effects.into_iter().collect();
        let [Effect::Journal { .. }, Effect::Transmit(bytes)] = &effects[..] else {
            panic!("{effects:?}");
        };
        let message = String::from_utf8_lossy(bytes).replace('\x01', "|");
        let is_shown = |field: &&str| {
            let tag = field.split('=').next().unwrap_or_default();
            !["8", "9", "49", "56", "52", "10", ""].contains(&tag)
        };
        message
            .split('|')
            .filter(is_shown)
            .collect::<Vec<_>>()
            .join("|")
    }

    /// The MsgType, MsgSeqNum and NewSeqNo of a message written with pipes.
    fn summary(message: &str) -> String {
        let wanted = ["35=", "34=", "36="];
        let fields = message
            .split('|')
            .filter(|field| wanted.iter().any(|tag| field.starts_with(tag)));
        fields.collect::<Vec<_>>().join(" ")
    }

    fn logged_on() -> Connection {
        let mut connection = Connection::initiate(config(), at(0));
        let _ = connection.handle_deadline(at(0));
        let _ = connection.handle_message(inbound("A"), at(0));
        connection
    }

    fn order() -> RawMessage {
        let mut body = FieldWriter::new();
        body.write_str(Tag(11), "ORDER-1").unwrap();
        body.finish()
    }
}
