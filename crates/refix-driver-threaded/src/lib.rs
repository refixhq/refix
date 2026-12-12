#![doc = include_str!("../README.md")]

use refix_message::stream::Outcome;
use refix_message::{Dialect, MessageStream, Outbound, RawMessage, TimePrecision, UtcTimestamp};
use refix_session::{
    Effect, Effects, Event, MonotonicTime, Now, RejectError, RejectReason, SendError, Session,
    SessionConfig,
};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{io, thread};

pub struct Driver<A> {
    address: A,
    clock: Clock,
    events: VecDeque<Event>,
    session: Session,
    transport: Option<Transport>,
}

impl<A: ToSocketAddrs> Driver<A> {
    /// Creates the driver of a session that connects to `address`.
    pub fn initiator(address: A, config: SessionConfig) -> Self {
        let clock = Clock::start();
        let session = Session::initiator(config, clock.now());

        Self {
            address,
            clock,
            events: VecDeque::new(),
            session,
            transport: None,
        }
    }

    /// Runs the session until it has something to tell the application.
    pub fn next_event(&mut self) -> Event {
        loop {
            if let Some(event) = self.events.pop_front() {
                return event;
            }
            let effects = self.wait();
            self.carry_out(effects);
        }
    }

    /// Sends a message from the application.
    ///
    /// The session writes its own fields, such as MsgSeqNum (34) and SendingTime (52). A message
    /// built to be sent must not hold one of them, that is an error. A received message can be
    /// sent as it is, and the session replaces those fields with its own.
    pub fn send<'a>(&mut self, message: impl Outbound<'a>) -> Result<(), SendError> {
        let effects = self.session.send(message, self.clock.now())?;
        self.carry_out(effects);

        Ok(())
    }

    /// Sends a message of `msg_type` with `fields` from the application.
    ///
    /// It is an error for `fields` to hold a field that framing or a session writes.
    pub fn send_raw(&mut self, msg_type: &str, fields: RawMessage) -> Result<(), SendError> {
        let effects = self.session.send_raw(msg_type, fields, self.clock.now())?;
        self.carry_out(effects);

        Ok(())
    }

    /// Rejects a message from the counterparty.
    ///
    /// `message` is the message as the driver reported it.
    pub fn reject(
        &mut self,
        message: &RawMessage,
        reason: RejectReason,
    ) -> Result<(), RejectError> {
        let effects = self.session.reject(message, reason, self.clock.now())?;
        self.carry_out(effects);

        Ok(())
    }

    /// Waits for the next thing to tell the session and tells it.
    fn wait(&mut self) -> Effects {
        loop {
            let now = self.clock.now();
            let wait = until(self.session.deadline(), now);
            if wait.is_zero() {
                return self.session.handle_deadline(now);
            }

            let Some(transport) = &mut self.transport else {
                thread::sleep(wait);
                continue;
            };
            match transport.stream.next_message() {
                Outcome::Message(message) => return self.session.handle_message(message, now),
                Outcome::Garbled { .. } => return self.session.handle_garbled(),
                Outcome::Incomplete => {}
            }
            match transport.read(wait) {
                Ok(0) => return self.disconnected(),
                Ok(_) => {}
                Err(error) if is_timeout(&error) => {}
                Err(_) => return self.disconnected(),
            }
        }
    }

    fn carry_out(&mut self, effects: Effects) {
        for effect in effects {
            match effect {
                Effect::Report(event) => self.events.push_back(event),
                // TODO: persistence comes later
                Effect::Journal { .. } => {}
                Effect::Transmit(bytes) => self.transmit(&bytes),
                Effect::Connect => self.connect(),
                Effect::Disconnect => self.disconnect(),
            }
        }
    }

    fn transmit(&mut self, bytes: &[u8]) {
        if let Some(transport) = &mut self.transport
            && transport.socket.write_all(bytes).is_err()
        {
            let effects = self.disconnected();
            self.carry_out(effects);
        }
    }

    fn connect(&mut self) {
        let effects = match TcpStream::connect(&self.address) {
            Ok(socket) => {
                self.transport = Some(Transport {
                    socket,
                    stream: MessageStream::new(Dialect::new()),
                });
                self.session.handle_connected(self.clock.now())
            }
            Err(_) => self.session.handle_connect_failed(self.clock.now()),
        };
        self.carry_out(effects);
    }

    fn disconnect(&mut self) {
        if let Some(transport) = self.transport.take() {
            let _ = transport.socket.shutdown(Shutdown::Both);
        }
    }

    /// Drops a connection that was lost, and tells the session.
    fn disconnected(&mut self) -> Effects {
        self.transport = None;
        self.session.handle_disconnected(self.clock.now())
    }
}

/// An open connection and the stream that frames what arrives on it.
struct Transport {
    socket: TcpStream,
    stream: MessageStream,
}

impl Transport {
    /// Reads what has arrived into the stream, waiting no longer than `wait`.
    fn read(&mut self, wait: Duration) -> io::Result<usize> {
        let mut buffer = [0; 4096];
        self.socket.set_read_timeout(Some(wait))?;
        let read = self.socket.read(&mut buffer)?;
        self.stream.feed(&buffer[..read]);

        Ok(read)
    }
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

/// How long to wait for `deadline`.
///
/// Returns zero when the `deadline` has been reached.
fn until(deadline: MonotonicTime, now: Now) -> Duration {
    let nanos = deadline.nanos().saturating_sub(now.monotonic.nanos());
    Duration::from_nanos(nanos)
}

struct Clock {
    started: Instant,
}

impl Clock {
    fn start() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    fn now(&self) -> Now {
        let monotonic = self.started.elapsed().as_nanos() as u64;
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the system clock is set after 1970")
            .as_nanos() as i64;

        Now {
            monotonic: MonotonicTime::from_nanos(monotonic),
            utc: UtcTimestamp::new(utc, TimePrecision::NANOS),
        }
    }
}
