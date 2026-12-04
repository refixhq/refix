#![doc = include_str!("../README.md")]

use refix_message::{TimePrecision, UtcTimestamp};
use refix_session::{Effects, MonotonicTime, Now, Session, SessionConfig};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Runs a session that connects to `address`.
pub fn run(address: impl ToSocketAddrs, config: SessionConfig) -> ! {
    let clock = Clock::start();
    let session = Session::initiator(config, clock.now());
    let mut driver = Driver {
        address,
        clock,
        session,
        socket: None,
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
    socket: Option<TcpStream>,
}

impl<A: ToSocketAddrs> Driver<A> {
    /// Waits for the session's deadline, and tells the session it has come.
    fn wait(&mut self) -> Effects {
        todo!()
    }

    fn carry_out(&mut self, effects: Effects) {
        todo!()
    }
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
