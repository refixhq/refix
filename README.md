<div align="center">

# ReFIX

[![crates-badge]](https://crates.io/crates/refix)
[![pypi-badge]](https://pypi.org/project/refix/)
[![docs-badge]](https://docs.rs/refix)
[![codecov](https://codecov.io/gh/refixhq/refix/graph/badge.svg?token=S738KU2U1K)](https://codecov.io/gh/refixhq/refix)
[![CI](https://github.com/refixhq/refix/actions/workflows/ci.yml/badge.svg)](https://github.com/refixhq/refix/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)][license-mit]
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)][license-apache]

**ReFIX is a FIX protocol engine written in pure Rust with first-party bindings for Python.**

[Documentation](https://refix.dev)

</div>

> [!WARNING]
> ReFIX is in early development. Currently, it supports reading TagValue FIX messages, writing them by tag, code
> generation for typed messages and building them in Python. Building typed messages in Rust, the network and
> session layers are not implemented yet, and APIs change between 0.x releases.

## Quick start

The Python bindings require Python 3.12 or later.

```sh
pip install refix refix-fix44
```

```python
import refix
from refix_fix44 import CODEC, NewOrderSingle

for record in refix.decode_log("fix.log", CODEC):
    if isinstance(record.message, NewOrderSingle):
        print(record.message.header.sender_comp_id, record.message.cl_ord_id)
```

In Rust, `cargo add refix refix-fix44`; see [refix-fix44]. For FIX 4.2, use `refix-fix42` in either language.

## Why ReFIX?

ReFIX builds FIX building blocks with first-class support for both Rust and Python. See
the [longer blog post](https://davidsteiner.dev/writing/refix-a-new-fix-engine) for the motivations. If you need a
complete FIX 4.4 engine today, see [HotFIX](https://github.com/Validus-Risk-Management/hotfix), which I built before
ReFIX.

Reading a message from Python is 7 to 9 times faster than the QuickFIX Python bindings and 60 to 90 times faster
than simplefix. Writing one is 8 to 10 times faster than simplefix. See the [benchmarks].

## Near-term goals

Reading and typing messages works in both languages, and Python builds typed messages. Planned next:

- stock packages for more FIX versions
- building typed messages in Rust
- the session layer

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE][license-apache] or
  https://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT][license-mit] or
  https://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.


[crates-badge]: https://img.shields.io/crates/v/refix.svg

[pypi-badge]: https://img.shields.io/pypi/v/refix.svg

[docs-badge]: https://docs.rs/refix/badge.svg

[license-mit]: https://github.com/refixhq/refix/blob/main/LICENSE-MIT

[license-apache]: https://github.com/refixhq/refix/blob/main/LICENSE-APACHE

[benchmarks]: https://refix.dev/benchmarks/

[refix-fix44]: https://crates.io/crates/refix-fix44