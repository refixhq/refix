# refix

FIX message processing for Python, powered by Rust. These are the Python bindings
of [ReFIX](https://refix.dev). Requires Python 3.12 or later.

ReFIX reads and writes FIX messages today, by tag or as typed messages. Running
sessions is planned next: see the [roadmap](https://refix.dev/roadmap/). APIs
still change between 0.x releases, so pin the version you use.

```python
import refix

for record in refix.read_log("fix.log"):
    print(record.prefix, record.message.get(35), record.diagnostics)
```

`read_log` reads logs as they are: any separator, a logger's prefix before each message, and
messages with a wrong BodyLength or CheckSum or cut short, reported in `record.diagnostics`.
`refix.MessageStream` reads a session's bytes strictly, and `refix.Tokenizer` reads a single frame.
`refix.FieldWriter` writes fields by tag, `refix.frame_raw` frames them into a message, and
`refix.frame` frames a typed message.

Typed messages come from generated code: `refix-fix44` for FIX 4.4, or
`refix-cli` for your own dictionary. `refix.decode_log` reads a log as typed
messages through the generated module's `CODEC`, and a generated class builds
its message from keywords.

Reading a message is 7 to 9 times faster than the QuickFIX Python bindings and 60 to 90 times faster than simplefix.
Writing one is 8 to 10 times faster than simplefix. See the [benchmarks](https://refix.dev/benchmarks/).

Up to 0.2, this package was published as `refix-engine`. Uninstall that before installing `refix`, as both
provide the same module.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
