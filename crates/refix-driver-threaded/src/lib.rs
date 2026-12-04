#![doc = include_str!("../README.md")]

use refix_message::{Dialect, MessageStream, TimePrecision, UtcTimestamp};
use refix_session::{Effect, Effects, MonotonicTime, Now, Session, SessionConfig};
use std::io::Write;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Runs a session that connects to `address`.
pub fn run(address: impl ToSocketAddrs, config: SessionConfig) -> ! {
    let clock = Clock::start();
    let session = Session::initiator(config, clock.now());
    let mut driver = Driver {
        address,
        clock,
        session,
        transport: None,
    };

    loop {
        let effects = driver.wait();
        driver.carry_out(effects);
    }
}

struct Driver<A> {
    address: A,
    clock: Clock,
    session: Session,
    transport: Option<Transport>,
}

impl<A: ToSocketAddrs> Driver<A> {
    /// Waits for the session's deadline, and tells the session it has come.
    fn wait(&mut self) -> Effects {
        let now = self.clock.now();
        let deadline = self.session.deadline();
        let wait = deadline.nanos().saturating_sub(now.monotonic.nanos());
        thread::sleep(Duration::from_nanos(wait));
        self.session.handle_deadline(self.clock.now())
    }

    fn carry_out(&mut self, effects: Effects) {
        for effect in effects {
            match effect {
                // TODO: persistence comes later.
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
            self.transport = None;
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
}

/// An open connection and the stream that frames what arrives on it.
struct Transport {
    socket: TcpStream,
    stream: MessageStream,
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
