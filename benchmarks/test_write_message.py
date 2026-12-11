from collections.abc import Callable
from datetime import UTC, date, datetime
from decimal import Decimal

import pytest
import refix
import simplefix

import messages

Writer = Callable[[], bytes]

HEADER = [
    (34, b"123"),
    (49, b"BROKER"),
    (56, b"CLIENT"),
    (52, b"20260731-10:00:00.123"),
]
BODY = [
    (37, b"ORD0001"),
    (11, b"CLT0001"),
    (17, b"EXEC0001"),
    (150, b"F"),
    (39, b"2"),
    (1, b"ACC001"),
    (55, b"EURUSD"),
    (54, b"1"),
    (38, b"1000000"),
    (40, b"2"),
    (44, b"1.0925"),
    (15, b"USD"),
    (59, b"0"),
    (32, b"1000000"),
    (31, b"1.0925"),
    (30, b"XOFF"),
    (151, b"0"),
    (14, b"1000000"),
    (6, b"1.0925"),
    (75, b"20260731"),
    (64, b"20260804"),
    (60, b"20260731-10:00:00.120"),
]

SENT = datetime(2026, 7, 31, 10, 0, 0, 123000, tzinfo=UTC)
TRADED = datetime(2026, 7, 31, 10, 0, 0, 120000, tzinfo=UTC)
TRADE_DATE = date(2026, 7, 31)
SETTL_DATE = date(2026, 8, 4)
QUANTITY = 1000000
PRICE = Decimal("1.0925")


def refix_writer() -> Writer:
    def write() -> bytes:
        header = refix.FieldWriter()
        header.write_int(34, 123)
        header.write_str(49, "BROKER")
        header.write_str(56, "CLIENT")
        header.write_utc_timestamp(52, SENT)

        body = refix.FieldWriter()
        body.write_str(37, "ORD0001")
        body.write_str(11, "CLT0001")
        body.write_str(17, "EXEC0001")
        body.write_str(150, "F")
        body.write_str(39, "2")
        body.write_str(1, "ACC001")
        body.write_str(55, "EURUSD")
        body.write_str(54, "1")
        body.write_int(38, QUANTITY)
        body.write_str(40, "2")
        body.write_decimal(44, PRICE)
        body.write_str(15, "USD")
        body.write_str(59, "0")
        body.write_int(32, QUANTITY)
        body.write_decimal(31, PRICE)
        body.write_str(30, "XOFF")
        body.write_int(151, 0)
        body.write_int(14, QUANTITY)
        body.write_decimal(6, PRICE)
        body.write_date(75, TRADE_DATE)
        body.write_date(64, SETTL_DATE)
        body.write_utc_timestamp(60, TRADED)

        return refix.frame("FIX.4.4", "8", header.finish(), body.finish()).bytes

    return write


def refix_raw_writer() -> Writer:
    def write() -> bytes:
        header = refix.FieldWriter()
        for tag, value in HEADER:
            header.write(tag, value)
        body = refix.FieldWriter()
        for tag, value in BODY:
            body.write(tag, value)

        return refix.frame("FIX.4.4", "8", header.finish(), body.finish()).bytes

    return write


def refix_message_writer() -> Writer:
    fix44 = pytest.importorskip("refix_fix44")

    def write() -> bytes:
        header = refix.FieldWriter()
        header.write_int(34, 123)
        header.write_str(49, "BROKER")
        header.write_str(56, "CLIENT")
        header.write_utc_timestamp(52, SENT)

        report = fix44.ExecutionReport(
            order_id="ORD0001",
            cl_ord_id="CLT0001",
            exec_id="EXEC0001",
            exec_type=fix44.ExecType.TRADE,
            ord_status=fix44.OrdStatus.FILLED,
            account="ACC001",
            instrument=fix44.Instrument(symbol="EURUSD"),
            side=fix44.Side.BUY,
            order_qty_data=fix44.OrderQtyData(order_qty=QUANTITY),
            ord_type=fix44.OrdType.LIMIT,
            price=PRICE,
            currency="USD",
            time_in_force=fix44.TimeInForce.DAY,
            last_qty=QUANTITY,
            last_px=PRICE,
            last_mkt="XOFF",
            leaves_qty=0,
            cum_qty=QUANTITY,
            avg_px=PRICE,
            trade_date=TRADE_DATE,
            settl_date=SETTL_DATE,
            transact_time=TRADED,
        )

        return refix.frame("FIX.4.4", "8", header.finish(), report.raw).bytes

    return write


def simplefix_writer() -> Writer:
    def write() -> bytes:
        message = simplefix.FixMessage()
        message.append_pair(8, "FIX.4.4")
        message.append_pair(35, "8")
        message.append_pair(34, 123)
        message.append_pair(49, "BROKER")
        message.append_pair(56, "CLIENT")
        message.append_utc_timestamp(52, SENT)
        message.append_pair(37, "ORD0001")
        message.append_pair(11, "CLT0001")
        message.append_pair(17, "EXEC0001")
        message.append_pair(150, "F")
        message.append_pair(39, "2")
        message.append_pair(1, "ACC001")
        message.append_pair(55, "EURUSD")
        message.append_pair(54, "1")
        message.append_pair(38, QUANTITY)
        message.append_pair(40, "2")
        message.append_pair(44, PRICE)
        message.append_pair(15, "USD")
        message.append_pair(59, "0")
        message.append_pair(32, QUANTITY)
        message.append_pair(31, PRICE)
        message.append_pair(30, "XOFF")
        message.append_pair(151, 0)
        message.append_pair(14, QUANTITY)
        message.append_pair(6, PRICE)
        message.append_pair(75, TRADE_DATE.strftime("%Y%m%d"))
        message.append_pair(64, SETTL_DATE.strftime("%Y%m%d"))
        message.append_utc_timestamp(60, TRADED)

        return message.encode()

    return write


def simplefix_raw_writer() -> Writer:
    def write() -> bytes:
        message = simplefix.FixMessage()
        message.append_pair(8, b"FIX.4.4")
        message.append_pair(35, b"8")
        for tag, value in HEADER:
            message.append_pair(tag, value)
        for tag, value in BODY:
            message.append_pair(tag, value)

        return message.encode()

    return write


def quickfix_writer() -> Writer:
    quickfix = pytest.importorskip("quickfix")

    def timestamp(value: datetime):
        return quickfix.UtcTimeStamp(
            value.hour,
            value.minute,
            value.second,
            value.microsecond // 1000,
            value.day,
            value.month,
            value.year,
        )

    def write() -> bytes:
        message = quickfix.Message()
        header = message.getHeader()
        header.setField(quickfix.StringField(8, "FIX.4.4"))
        header.setField(quickfix.StringField(35, "8"))
        header.setField(quickfix.IntField(34, 123))
        header.setField(quickfix.StringField(49, "BROKER"))
        header.setField(quickfix.StringField(56, "CLIENT"))
        header.setField(quickfix.UtcTimeStampField(52, timestamp(SENT), 3))
        message.setField(quickfix.StringField(37, "ORD0001"))
        message.setField(quickfix.StringField(11, "CLT0001"))
        message.setField(quickfix.StringField(17, "EXEC0001"))
        message.setField(quickfix.StringField(150, "F"))
        message.setField(quickfix.StringField(39, "2"))
        message.setField(quickfix.StringField(1, "ACC001"))
        message.setField(quickfix.StringField(55, "EURUSD"))
        message.setField(quickfix.StringField(54, "1"))
        message.setField(quickfix.IntField(38, QUANTITY))
        message.setField(quickfix.StringField(40, "2"))
        message.setField(quickfix.DoubleField(44, float(PRICE)))
        message.setField(quickfix.StringField(15, "USD"))
        message.setField(quickfix.StringField(59, "0"))
        message.setField(quickfix.IntField(32, QUANTITY))
        message.setField(quickfix.DoubleField(31, float(PRICE)))
        message.setField(quickfix.StringField(30, "XOFF"))
        message.setField(quickfix.IntField(151, 0))
        message.setField(quickfix.IntField(14, QUANTITY))
        message.setField(quickfix.DoubleField(6, float(PRICE)))
        message.setField(quickfix.StringField(75, TRADE_DATE.strftime("%Y%m%d")))
        message.setField(quickfix.StringField(64, SETTL_DATE.strftime("%Y%m%d")))
        message.setField(quickfix.UtcTimeStampField(60, timestamp(TRADED), 3))

        return message.toString().encode()

    return write


def quickfix_raw_writer() -> Writer:
    quickfix = pytest.importorskip("quickfix")

    def write() -> bytes:
        message = quickfix.Message()
        header = message.getHeader()
        header.setField(quickfix.StringField(8, "FIX.4.4"))
        header.setField(quickfix.StringField(35, "8"))
        for tag, value in HEADER:
            header.setField(quickfix.StringField(tag, value.decode()))
        for tag, value in BODY:
            message.setField(quickfix.StringField(tag, value.decode()))

        return message.toString().encode()

    return write


@pytest.mark.benchmark(group="write one message, typed values")
@pytest.mark.parametrize(
    "writer",
    [refix_writer, simplefix_writer, quickfix_writer],
    ids=["refix", "simplefix", "quickfix"],
)
def test_write_message(benchmark, writer):
    write = writer()

    frame = benchmark(write)

    assert fields(frame) == fields(messages.execution_report())


@pytest.mark.benchmark(group="write one message, typed message")
def test_write_typed_message(benchmark):
    write = refix_message_writer()

    frame = benchmark(write)

    assert fields(frame) == fields(messages.execution_report())


@pytest.mark.benchmark(group="write one message, raw values")
@pytest.mark.parametrize(
    "writer",
    [refix_raw_writer, simplefix_raw_writer, quickfix_raw_writer],
    ids=["refix", "simplefix", "quickfix"],
)
def test_write_message_raw(benchmark, writer):
    write = writer()

    frame = benchmark(write)

    assert fields(frame) == fields(messages.execution_report())


def fields(frame: bytes) -> list[tuple[int, bytes]]:
    """Return the fields of a frame sorted by tag, as QuickFIX writes them in its own order."""
    return sorted(refix.Tokenizer().tokenize(frame).entries())
