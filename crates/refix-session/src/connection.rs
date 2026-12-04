use crate::messages::Logon;
use crate::{Effect, Effects, MonotonicTime, Now, SessionConfig, tags};
use refix_message::{FieldWriter, RawMessage, WriteError, frame};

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
        let mut effects = Effects::new();
        match self.phase {
            Phase::LoggingOn { deadline, .. } if now.monotonic < deadline => {}
            Phase::LoggingOn {
                logon_sent: false, ..
            } => {
                let logon = Logon {
                    heartbeat_seconds: self.config.heartbeat_seconds,
                };
                self.send(Logon::MSG_TYPE, &logon.body(), now, &mut effects);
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
            Phase::Ended => {}
        }

        effects
    }

    /// Whether this connection is over.
    pub fn has_ended(&self) -> bool {
        matches!(self.phase, Phase::Ended)
    }

    fn send(&mut self, msg_type: &str, body: &RawMessage, now: Now, effects: &mut Effects) {
        let sequence = self.next_outbound;
        let message = self
            .framed(msg_type, body, sequence, now)
            .expect("the configuration was checked and the session writes no framing field");
        let bytes = message.bytes().clone();
        effects.push(Effect::Journal {
            sequence,
            bytes: bytes.clone(),
        });
        effects.push(Effect::Transmit(bytes));
        self.next_outbound += 1;
    }

    fn framed(
        &self,
        msg_type: &str,
        body: &RawMessage,
        sequence: u64,
        now: Now,
    ) -> Result<RawMessage, WriteError> {
        let sending_time = now.utc.with_precision(self.config.sending_time_precision);
        let mut header = FieldWriter::new();
        header.write_str(tags::SENDER_COMP_ID, &self.config.sender_comp_id)?;
        header.write_str(tags::TARGET_COMP_ID, &self.config.target_comp_id)?;
        header.write_int(tags::MSG_SEQ_NUM, sequence as i64);
        header.write_utc_timestamp(tags::SENDING_TIME, sending_time);
        frame(&self.config.begin_string, msg_type, &header.finish(), body)
    }
}
