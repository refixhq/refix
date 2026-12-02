# refix-session

The session layer of [ReFIX](https://refix.dev).

> This crate is in development and is not published. It cannot run a session yet.

This is the future home of the pure session core.
It does no I/O, reads no clock and starts no threads.
A driver - code that owns the socket and the clock - feeds
it messages and the time.
It returns effects, such as what to send, store and report.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
