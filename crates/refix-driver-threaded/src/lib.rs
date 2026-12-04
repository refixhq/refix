#![doc = include_str!("../README.md")]

use refix_session::SessionConfig;
use std::net::ToSocketAddrs;

/// Runs a session that connects to `address`.
pub fn run(address: impl ToSocketAddrs, config: SessionConfig) -> ! {
    todo!()
}
