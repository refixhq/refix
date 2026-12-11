# Benchmarks

ReFIX against [simplefix](https://pypi.org/project/simplefix/) and the Python bindings of
[QuickFIX](https://pypi.org/project/quickfix/), on reading and writing messages. All three are called from
Python, so these are not numbers for QuickFIX in C++.

## Running

```sh
just sync
just pycompare
```

`just pycompare` generates `refix-fix44` for the typed message cases, which are skipped without it.

QuickFIX compiles its C++ engine on install, so it is opt-in. Its cases are skipped without it.

```sh
uv sync --project python/refix-engine --group quickfix
just pycompare
```

## Results

Measured on a MacBook Pro with an Apple M3 Max, running macOS 26.3 and Python 3.12.13.

| Library     | Version |
|-------------|---------|
| refix       | 0.16.0  |
| refix-fix44 | 0.15.0  |
| simplefix   | 1.0.17  |
| quickfix    | 1.16.0  |

The message is a 30-field ExecutionReport. Raw values are handled as the library stores them. Typed
values are a `str`, an `int`, a `Decimal`, a `date` and a `datetime`.

Median in microseconds, with the ratio to ReFIX.

### Read one message

Parse the message and read ClOrdID, OrderQty, Price and TransactTime.

|           | Raw values  | Typed values |
|-----------|-------------|--------------|
| ReFIX     | 0.46        | 0.75         |
| QuickFIX  | 3.46 (7.5x) | 6.63 (8.8x)  |
| simplefix | 40.54 (88x) | 44.00 (59x)  |

Through a typed message of `refix-fix44`, ReFIX takes 1.33.

### Write one message

Write the 4 header fields and 22 body fields, and frame them with BodyLength and CheckSum.

|           | Raw values   | Typed values |
|-----------|--------------|--------------|
| ReFIX     | 1.75         | 2.17         |
| simplefix | 13.92 (8.0x) | 20.96 (9.7x) |
| QuickFIX  | 21.33 (12x)  | 25.79 (12x)  |

Through a typed message of `refix-fix44`, ReFIX takes 3.42.

> [!WARNING]
> The QuickFIX row is not a fair comparison. QuickFIX writes the header fields in its own order and the body
> fields by tag number. ReFIX and simplefix write them in the order given.
