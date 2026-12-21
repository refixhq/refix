import copy
import enum
from datetime import UTC, date, datetime, time
from decimal import Decimal
from typing import Any

import pytest
import refix
from refix import fields, values
from refix.enums import Unrecognized
from refix.errors import InvalidValueError, MissingFieldError, WriteError
from test_raw_message import tokenize_bytes
from test_tokenizer import tokenize_body

PARTIES = refix.GroupTable(453, 448, (448, 452), ())
KNOWN = refix.KnownTags((35, 55, 448, 452, 453))


class Side(enum.StrEnum):
    BUY = "1"
    SELL = "2"


class PartyRole(enum.IntEnum):
    EXECUTING_FIRM = 1
    CLIENT_ID = 3


class QuoteCondition(enum.StrEnum):
    OPEN = "A"
    CLOSED = "B"


class PtysSubGrp(fields.GroupInstance):
    party_sub_id = fields.Str(523)


class Parties(fields.GroupInstance):
    party_id = fields.Str(448)
    party_role = fields.Int(452, PartyRole)
    party_sub_ids = fields.Group(802, PtysSubGrp)


class Header(fields.Component):
    class Hops(fields.GroupInstance):
        hop_comp_id = fields.Str(628)

    sender_comp_id = fields.Str(49)
    on_behalf_of_comp_id = fields.Str(115)
    hops = fields.Group(627, Hops)


class Trailer(fields.Component):
    signature_length = fields.Int(93)


class UnderlyingInstrument(fields.Component):
    underlying_symbol = fields.Str(311)
    underlying_security_id = fields.Str(309)


class UndInstrmtGrp(fields.GroupInstance):
    underlying_instrument = fields.View(UnderlyingInstrument)


class NewOrderSingle(fields.Message):
    header = fields.View(Header)
    exec_inst = fields.MultipleValues(18)
    order_qty = fields.Int(38)
    poss_dup_flag = fields.Bool(43)
    price = fields.Decimal(44)
    sending_time = fields.UtcTimestamp(52)
    side = fields.Str(54, Side)
    sending_time_ns = fields.UtcTimestampNs(52)
    symbol = fields.Str(55)
    text = fields.Str(58)
    transact_time = fields.UtcTimestamp(60)
    transact_time_ns = fields.UtcTimestampNs(60)
    trade_date = fields.Date(75)
    raw_data = fields.Bytes(96)
    locate_reqd = fields.Bool(114)
    maturity_month_year = fields.MonthYear(200)
    md_entry_time = fields.Time(273)
    md_entry_time_ns = fields.TimeNs(273)
    quote_condition = fields.MultipleValues(276, QuoteCondition)
    party_role = fields.Int(452, PartyRole)
    party_ids = fields.Group(453, Parties)
    underlyings = fields.Group(711, UndInstrmtGrp)
    trailer = fields.View(Trailer)


class CustomOrder(NewOrderSingle):
    desk = fields.Str(9001)


class ExecutionReport(fields.Message):
    order_id = fields.Str(37, required=True)
    side = fields.Str(54, Side, required=True)
    msg_seq_num = fields.Uint(34)
    text = fields.Str(58)
    party_ids = fields.Group(453, Parties, required=True)


class Instrument(fields.Component):
    symbol = fields.Str(55)


class SequenceReset(fields.Message):
    new_seq_no = fields.Uint(36)


class News(fields.Message):
    headline = fields.Str(148)
    raw_data_length = fields.Uint(95)
    raw_data = fields.Bytes(96, length=95)


class SecurityDefinition(fields.Message):
    security_req_id = fields.Str(320)
    instrument = fields.View(Instrument)
    text = fields.Str(58)


class Seal(fields.Component):
    signature = fields.Bytes(89, length=93)


class Signed(fields.Message):
    seal = fields.View(Seal)


class Attachment(fields.GroupInstance):
    name = fields.Str(58)
    content = fields.Bytes(96, length=95)


class Sealed(fields.GroupInstance):
    signature = fields.Bytes(89, length=93)


class Email(fields.Message):
    attachments = fields.Group(700, Attachment)
    seals = fields.Group(701, Sealed)


class Empty(fields.GroupInstance):
    pass


class EmptyHolder(fields.Message):
    empties = fields.Group(453, Empty)


class Plain:
    symbol = fields.Str(55)
    party_ids = fields.Group(453, Parties)
    header = fields.View(Header)


def order() -> refix.RawMessage:
    return tokenize_body("35=D|453=2|448=AL|452=1|448=BOB|55=ACME|")


def parties() -> tuple[refix.Scope, ...]:
    instances = order().get_group(PARTIES, KNOWN)
    assert instances is not None
    return instances


class TestMessage:
    def test_keeps_its_raw_message(self):
        raw = order()

        assert NewOrderSingle(raw).raw is raw

    def test_from_raw_returns_the_subclass(self):
        raw = order()

        message = NewOrderSingle.from_raw(raw)

        assert type(message) is NewOrderSingle
        assert message.raw is raw

    def test_the_repr_names_the_subclass(self):
        message = NewOrderSingle(tokenize_body("35=D|58=hello|"))

        assert repr(message) == "NewOrderSingle(8=FIX.4.4|9=14|35=D|58=hello|10=166)"

    def test_a_scope_raises(self):
        scope: Any = parties()[0]

        with pytest.raises(TypeError):
            NewOrderSingle(scope)

    def test_raw_by_keyword_raises(self):
        message: Any = NewOrderSingle

        with pytest.raises(TypeError):
            message(raw=order())

    def test_from_raw_by_keyword_raises(self):
        message: Any = NewOrderSingle

        with pytest.raises(TypeError):
            message.from_raw(raw=order())


class TestBuild:
    def test_a_message_with_no_keywords_has_no_fields(self):
        message = NewOrderSingle()

        assert message.raw.bytes == b""
        assert message.symbol is None

    def test_a_component_with_no_keywords_has_no_fields(self):
        instrument = Instrument()

        assert isinstance(instrument.raw, refix.RawMessage)
        assert instrument.symbol is None

    def test_a_group_instance_with_no_keywords_has_no_fields(self):
        party = Parties()

        assert isinstance(party.raw, refix.Scope)
        assert party.party_id is None

    @pytest.mark.parametrize(
        "part", [Instrument(symbol="ACME"), Parties(party_id="AL")]
    )
    def test_a_built_part_gives_the_same_raw_object_each_time(
        self, part: Instrument | Parties
    ):
        assert part.raw is part.raw

    def test_a_built_component_reads_its_groups(self):
        header = Header(
            hops=[Header.Hops(hop_comp_id="A"), Header.Hops(hop_comp_id="B")]
        )

        assert [hop.hop_comp_id for hop in header.hops] == ["A", "B"]

    def test_a_built_group_instance_reads_its_groups(self):
        party = Parties(party_sub_ids=[PtysSubGrp(party_sub_id="X")])

        assert [sub.party_sub_id for sub in party.party_sub_ids] == ["X"]

    def test_none_leaves_the_field_out(self):
        message = NewOrderSingle(symbol=None, party_ids=None)

        assert message.raw.bytes == b""

    @pytest.mark.parametrize("keyword", ["cl_ord_id", "transact_time_ns", "trailer"])
    def test_a_keyword_the_class_does_not_take_raises(self, keyword: str):
        expected = (
            f"NewOrderSingle\\(\\) got an unexpected keyword argument '{keyword}'"
        )

        with pytest.raises(TypeError, match=expected):
            NewOrderSingle(**{keyword: None})

    def test_a_keyword_of_a_base_class_is_taken(self):
        assert str(CustomOrder(desk="D1", symbol="ACME").raw) == "55=ACME|9001=D1"

    def test_the_fields_are_written_in_the_order_of_the_class(self):
        message = NewOrderSingle(text="hello", symbol="ACME")

        assert message.raw.bytes == b"55=ACME\x0158=hello\x01"

    def test_a_built_object_reads_what_it_was_given(self):
        assert NewOrderSingle(symbol="ACME").symbol == "ACME"
        assert Instrument(symbol="ACME").symbol == "ACME"
        assert Parties(party_id="AL").party_id == "AL"

    def test_a_member_of_an_enum_is_written(self):
        message = NewOrderSingle(side=Side.BUY)

        assert str(message.raw) == "54=1"
        assert message.side is Side.BUY

    def test_a_member_of_an_integer_enum_is_written(self):
        instance = Parties(party_role=PartyRole.CLIENT_ID)

        assert str(instance.raw) == "452=3"
        assert instance.party_role is PartyRole.CLIENT_ID

    def test_an_unrecognized_code_is_written(self):
        message = NewOrderSingle(side=Unrecognized("Z"), party_role=Unrecognized(99))

        assert str(message.raw) == "54=Z|452=99"
        assert message.side == Unrecognized("Z")
        assert message.party_role == Unrecognized(99)

    @pytest.mark.parametrize(
        ("keyword", "value", "expected"),
        [
            (
                "side",
                Unrecognized(5),
                "Unrecognized(value=5) cannot be written to side (54)",
            ),
            ("side", Unrecognized(""), "empty value for side (54)"),
            (
                "party_role",
                Unrecognized("3"),
                "Unrecognized(value='3') cannot be written to party_role (452)",
            ),
            (
                "party_role",
                Unrecognized(2**63),
                "Unrecognized(value=9223372036854775808) cannot be written to party_role (452)",
            ),
        ],
    )
    def test_an_unrecognized_code_that_cannot_be_written_raises(
        self, keyword: str, value: object, expected: str
    ):
        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(**{keyword: value})

        assert str(excinfo.value) == expected

    def test_a_component_is_written_in_its_place(self):
        message = SecurityDefinition(
            text="new", instrument=Instrument(symbol="ACME"), security_req_id="R1"
        )

        assert str(message.raw) == "320=R1|55=ACME|58=new"
        assert message.instrument.symbol == "ACME"

    def test_a_component_read_from_a_message_is_passed_on(self):
        received = SecurityDefinition(tokenize_body("35=d|320=R0|55=ACME|58=old|"))

        message = SecurityDefinition(
            security_req_id="R1", instrument=received.instrument
        )

        assert str(message.raw) == "320=R1|55=ACME"

    def test_a_message_holds_its_header_before_its_other_fields(self):
        header = Header(on_behalf_of_comp_id="DESK")

        message = NewOrderSingle(symbol="ACME", header=header)

        assert str(message.raw) == "115=DESK|55=ACME"
        assert message.header.on_behalf_of_comp_id == "DESK"

    def test_a_header_read_from_a_message_is_passed_on_without_session_fields(self):
        received = NewOrderSingle(tokenize_body("35=D|49=AL|115=DESK|55=ACME|"))

        message = NewOrderSingle(symbol="XYZ", header=received.header)

        assert str(message.raw) == "115=DESK|55=XYZ"

    def test_a_component_can_be_used_in_two_messages(self):
        instrument = Instrument(symbol="ACME")

        first = SecurityDefinition(security_req_id="R1", instrument=instrument)
        second = SecurityDefinition(security_req_id="R2", instrument=instrument)

        assert str(first.raw) == "320=R1|55=ACME"
        assert str(second.raw) == "320=R2|55=ACME"

    def test_a_component_with_no_fields_writes_nothing(self):
        assert SecurityDefinition(instrument=Instrument()).raw.bytes == b""

    def test_a_group_instance_takes_a_component(self):
        underlying = UnderlyingInstrument(underlying_symbol="ACME")

        instance = UndInstrmtGrp(underlying_instrument=underlying)

        assert str(instance.raw) == "311=ACME"
        assert instance.underlying_instrument.underlying_symbol == "ACME"

    @pytest.mark.parametrize(
        ("value", "given"),
        [(Trailer(), "Trailer"), ("ACME", "str")],
    )
    def test_an_object_of_another_class_raises(self, value: object, given: str):
        expected = f"instrument takes an object of Instrument, not {given}"

        with pytest.raises(TypeError, match=expected):
            SecurityDefinition(instrument=value)

    def test_a_group_is_written_after_its_count(self):
        parties = [
            Parties(party_id="AL", party_role=PartyRole.EXECUTING_FIRM),
            Parties(party_id="BOB"),
        ]

        message = NewOrderSingle(party_ids=parties, symbol="ACME")

        assert str(message.raw) == "55=ACME|453=2|448=AL|452=1|448=BOB"
        assert [party.party_id for party in message.party_ids] == ["AL", "BOB"]

    def test_a_group_inside_an_instance_is_written(self):
        subs = (PtysSubGrp(party_sub_id="X"), PtysSubGrp(party_sub_id="Y"))

        message = NewOrderSingle(party_ids=[Parties(party_id="AL", party_sub_ids=subs)])

        assert str(message.raw) == "453=1|448=AL|802=2|523=X|523=Y"
        (party,) = message.party_ids
        assert [sub.party_sub_id for sub in party.party_sub_ids] == ["X", "Y"]

    def test_instances_read_from_a_message_are_passed_on(self):
        received = NewOrderSingle(order())

        message = NewOrderSingle(
            party_ids=(*received.party_ids, Parties(party_id="CY"))
        )

        assert str(message.raw) == "453=3|448=AL|452=1|448=BOB|448=CY"

    def test_an_instance_that_starts_with_a_component_is_written(self):
        underlying = UnderlyingInstrument(underlying_symbol="ACME")

        message = NewOrderSingle(
            underlyings=[UndInstrmtGrp(underlying_instrument=underlying)]
        )

        assert str(message.raw) == "711=1|311=ACME"

    @pytest.mark.parametrize("empty", [(), []])
    def test_a_group_with_no_instances_is_left_out(self, empty: object):
        assert NewOrderSingle(party_ids=empty).raw.bytes == b""

    @pytest.mark.parametrize(
        "instance",
        [Parties(party_role=PartyRole.CLIENT_ID), Parties()],
    )
    def test_an_instance_without_its_first_field_raises(self, instance: Parties):
        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(party_ids=[instance])

        expected = (
            "an instance that does not start with field 448 "
            "cannot be written to party_ids (453)"
        )
        assert str(excinfo.value) == expected
        assert excinfo.value.tag == 453

    def test_an_instance_class_with_no_fields_raises(self):
        with pytest.raises(TypeError, match="'Empty' declares no fields"):
            EmptyHolder(empties=[Empty()])

    def test_multiple_values_are_written(self):
        message = NewOrderSingle(
            exec_inst=("1", "6"),
            quote_condition=[QuoteCondition.OPEN, Unrecognized("Z")],
        )

        assert str(message.raw) == "18=1 6|276=A Z"
        assert message.exec_inst == ("1", "6")
        assert message.quote_condition == (QuoteCondition.OPEN, Unrecognized("Z"))

    @pytest.mark.parametrize(
        ("value", "expected"),
        [
            ((), "empty value for exec_inst (18)"),
            (("A B",), "'A B' cannot be written to exec_inst (18)"),
            (("",), "'' cannot be written to exec_inst (18)"),
            (("A\x01",), "separator in the value for exec_inst (18)"),
        ],
    )
    def test_multiple_values_that_cannot_be_written_raise(
        self, value: tuple[str, ...], expected: str
    ):
        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(exec_inst=value)

        assert str(excinfo.value) == expected

    @pytest.mark.parametrize(
        ("declaration", "expected"),
        [
            (fields.Str(70, required=True), "a str"),
            (
                fields.Str(54, Side, required=True),
                "a member of Side or an Unrecognized",
            ),
            (
                fields.Int(452, PartyRole, required=True),
                "a member of PartyRole or an Unrecognized",
            ),
            (fields.Int(38, required=True), "an int"),
            (fields.Uint(36, required=True), "an int"),
            (fields.Decimal(44, required=True), "a Decimal or an int"),
            (fields.Bool(114, required=True), "a bool"),
            (fields.Bytes(96, required=True), "bytes"),
            (fields.Date(75, required=True), "a date"),
            (fields.Time(273, required=True), "a time or a values.Time"),
            (
                fields.UtcTimestamp(60, required=True),
                "a datetime or a values.UtcTimestamp",
            ),
            (fields.MonthYear(200, required=True), "a MonthYear"),
            (fields.MultipleValues(18, required=True), "a tuple or a list"),
            (fields.Group(453, Parties, required=True), "a tuple or a list"),
        ],
    )
    def test_none_for_a_required_keyword_raises(
        self, declaration: object, expected: str
    ):
        class Holder(fields.Message):
            value = declaration

        with pytest.raises(TypeError) as excinfo:
            Holder(value=None)

        assert str(excinfo.value) == f"value takes {expected}, not NoneType"

    @pytest.mark.parametrize(
        ("given", "missing"),
        [
            (
                {},
                "3 required keyword-only arguments: 'order_id', 'side', and 'party_ids'",
            ),
            (
                {"side": Side.BUY, "text": "partial"},
                "2 required keyword-only arguments: 'order_id' and 'party_ids'",
            ),
            (
                {"order_id": "VENUE-1", "side": Side.BUY},
                "1 required keyword-only argument: 'party_ids'",
            ),
        ],
    )
    def test_a_missing_required_keyword_raises(
        self, given: dict[str, Any], missing: str
    ):
        with pytest.raises(TypeError) as excinfo:
            ExecutionReport(**given)

        assert str(excinfo.value) == f"ExecutionReport() missing {missing}"

    def test_every_required_keyword_builds(self):
        report = ExecutionReport(
            party_ids=[Parties(party_id="AL")], side=Side.BUY, order_id="VENUE-1"
        )

        assert str(report.raw) == "37=VENUE-1|54=1|453=1|448=AL"

    def test_a_required_group_takes_no_instances(self):
        report = ExecutionReport(order_id="VENUE-1", side=Side.BUY, party_ids=())

        assert str(report.raw) == "37=VENUE-1|54=1"

    def test_the_required_length_of_data_is_not_missed(self):
        class Signed(fields.Message):
            signature_length = fields.Uint(93, required=True)
            signature = fields.Bytes(89, length=93)

        assert str(Signed(signature=b"abc").raw) == "93=3|89=abc"

    @pytest.mark.parametrize("keyword", ["begin_string", "msg_seq_num"])
    def test_a_field_that_framing_or_a_session_writes_has_no_keyword(
        self, keyword: str
    ):
        class Routed(fields.Message):
            begin_string = fields.Str(8)
            msg_seq_num = fields.Uint(34)
            on_behalf_of_comp_id = fields.Str(115)

        expected = f"Routed\\(\\) got an unexpected keyword argument '{keyword}'"

        with pytest.raises(TypeError, match=expected):
            Routed(**{keyword: None})

    def test_a_required_field_that_a_session_writes_is_not_missed(self):
        class Routed(fields.Message):
            msg_seq_num = fields.Uint(34, required=True)
            on_behalf_of_comp_id = fields.Str(115)

        assert str(Routed(on_behalf_of_comp_id="DESK").raw) == "115=DESK"

    def test_bytes_are_written(self):
        message = NewOrderSingle(raw_data=b"\xff\xfe")

        assert message.raw.bytes == b"96=\xff\xfe\x01"
        assert message.raw_data == b"\xff\xfe"

    @pytest.mark.parametrize(
        ("value", "expected"),
        [
            (b"", "empty value for raw_data (96)"),
            (b"a\x01b", "separator in the value for raw_data (96)"),
        ],
    )
    def test_bytes_that_cannot_be_written_raise(self, value: bytes, expected: str):
        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(raw_data=value)

        assert str(excinfo.value) == expected

    def test_data_is_written_after_its_length(self):
        message = News(raw_data=b"a\x01b", headline="late")

        assert message.raw.bytes == b"148=late\x0195=3\x0196=a\x01b\x01"
        assert message.raw_data_length == 3
        assert message.raw_data == b"a\x01b"

    def test_the_length_of_data_has_no_keyword(self):
        expected = "News\\(\\) got an unexpected keyword argument 'raw_data_length'"

        with pytest.raises(TypeError, match=expected):
            News(raw_data_length=3)

    def test_a_built_component_keeps_a_length_it_does_not_declare(self):
        message = Signed(seal=Seal(signature=b"a\x01b"))

        assert message.raw.bytes == b"93=3\x0189=a\x01b\x01"

    def test_a_read_component_keeps_a_length_it_does_not_declare(self):
        received = Signed.from_raw(Signed(seal=Seal(signature=b"ab")).raw)

        assert Signed(seal=received.seal).raw.bytes == b"93=2\x0189=ab\x01"

    def test_a_group_instance_reads_data_whose_length_it_does_not_declare(self):
        attachments = [
            Attachment(name="first", content=b"a\x01b"),
            Attachment(name="second", content=b"c"),
        ]

        email = Email(attachments=attachments)

        assert [attachment.content for attachment in email.attachments] == [
            b"a\x01b",
            b"c",
        ]

    def test_a_group_instance_that_starts_with_data_is_written(self):
        email = Email(seals=[Sealed(signature=b"ab")])

        assert email.raw.bytes == b"701=1\x0193=2\x0189=ab\x01"

    def test_empty_data_raises(self):
        with pytest.raises(WriteError) as excinfo:
            News(raw_data=b"")

        assert str(excinfo.value) == "empty value for raw_data (96)"

    def test_numbers_and_booleans_are_written(self):
        message = NewOrderSingle(
            order_qty=100, locate_reqd=True, price=Decimal("101.50")
        )

        assert str(message.raw) == "38=100|44=101.50|114=Y"
        assert str(SequenceReset(new_seq_no=7).raw) == "36=7"

    def test_dates_and_times_are_written(self):
        message = NewOrderSingle(
            transact_time=datetime(2026, 12, 9, 9, 30, 36, 120450, tzinfo=UTC),
            trade_date=date(2026, 12, 9),
            maturity_month_year=refix.MonthYear(2026, 12),
            md_entry_time=time(9, 30, 36, 120450),
        )

        expected = "60=20261209-09:30:36.120|75=20261209|200=202612|273=09:30:36.120"
        assert str(message.raw) == expected

    @pytest.mark.parametrize(
        ("precision", "expected"),
        [
            (0, "60=20261209-09:30:36"),
            (6, "60=20261209-09:30:36.120450"),
            (9, "60=20261209-09:30:36.120450000"),
        ],
    )
    def test_a_timestamp_is_written_with_its_precision(
        self, precision: int, expected: str
    ):
        now = datetime(2026, 12, 9, 9, 30, 36, 120450, tzinfo=UTC)

        message = NewOrderSingle(transact_time=values.UtcTimestamp(now, precision))

        assert str(message.raw) == expected

    def test_a_timestamp_is_written_from_nanoseconds(self):
        stamp = values.UtcTimestamp.from_ns(1_796_808_636_120_450_789, 9)

        message = NewOrderSingle(transact_time=stamp)

        assert str(message.raw) == "60=20261209-09:30:36.120450789"
        assert message.transact_time_ns == 1_796_808_636_120_450_789

    def test_a_time_is_written_with_its_precision(self):
        at = values.Time(time(9, 30, 36, 120450), 6)

        message = NewOrderSingle(md_entry_time=at)

        assert str(message.raw) == "273=09:30:36.120450"

    def test_a_time_is_written_from_nanoseconds(self):
        at = values.Time.from_ns(34_236_120_450_789, 9)

        message = NewOrderSingle(md_entry_time=at)

        assert str(message.raw) == "273=09:30:36.120450789"
        assert message.md_entry_time_ns == 34_236_120_450_789

    def test_a_time_without_a_time_zone_raises(self):
        naive = datetime(2026, 12, 9, 9, 30)  # noqa: DTZ001

        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(transact_time=naive)

        expected = f"{naive!r} cannot be written to transact_time (60)"
        assert str(excinfo.value) == expected
        assert excinfo.value.tag == 60

    @pytest.mark.parametrize(
        ("keyword", "value", "expected"),
        [
            ("symbol", 1, "symbol takes a str, not int"),
            ("raw_data", "abc", "raw_data takes bytes, not str"),
            (
                "party_ids",
                Parties(party_id="AL"),
                "party_ids takes a tuple or a list, not Parties",
            ),
            (
                "party_ids",
                [PtysSubGrp(party_sub_id="X")],
                "party_ids takes objects of Parties, not PtysSubGrp",
            ),
            ("exec_inst", "16", "exec_inst takes a tuple or a list, not str"),
            ("exec_inst", (1,), "exec_inst takes str values, not int"),
            (
                "quote_condition",
                ("A",),
                "quote_condition takes members of QuoteCondition or Unrecognized, not str",
            ),
            ("side", "1", "side takes a member of Side or an Unrecognized, not str"),
            (
                "party_role",
                3,
                "party_role takes a member of PartyRole or an Unrecognized, not int",
            ),
            ("order_qty", "1", "order_qty takes an int, not str"),
            ("order_qty", True, "order_qty takes an int, not bool"),
            ("price", 1.5, "price takes a Decimal or an int, not float"),
            ("locate_reqd", 1, "locate_reqd takes a bool, not int"),
            (
                "trade_date",
                datetime(2026, 12, 9, tzinfo=UTC),
                "trade_date takes a date, not datetime",
            ),
            (
                "md_entry_time",
                "09:30",
                "md_entry_time takes a time or a values.Time, not str",
            ),
            (
                "transact_time",
                date(2026, 12, 9),
                "transact_time takes a datetime or a values.UtcTimestamp, not date",
            ),
            (
                "maturity_month_year",
                "202612",
                "maturity_month_year takes a MonthYear, not str",
            ),
        ],
    )
    def test_a_value_of_another_type_raises(
        self, keyword: str, value: object, expected: str
    ):
        with pytest.raises(TypeError, match=expected):
            NewOrderSingle(**{keyword: value})

    @pytest.mark.parametrize(
        ("keyword", "value", "expected"),
        [
            (
                "order_qty",
                2**63,
                "9223372036854775808 cannot be written to order_qty (38)",
            ),
            ("new_seq_no", -1, "-1 cannot be written to new_seq_no (36)"),
            ("price", Decimal("NaN"), "NaN cannot be written to price (44)"),
        ],
    )
    def test_a_number_that_cannot_be_written_raises(
        self, keyword: str, value: object, expected: str
    ):
        message = SequenceReset if keyword == "new_seq_no" else NewOrderSingle

        with pytest.raises(WriteError) as excinfo:
            message(**{keyword: value})

        assert str(excinfo.value) == expected

    @pytest.mark.parametrize(
        ("symbol", "expected"),
        [
            ("", "empty value for symbol (55)"),
            ("a\x01b", "separator in the value for symbol (55)"),
        ],
    )
    def test_text_that_cannot_be_written_raises(self, symbol: str, expected: str):
        with pytest.raises(WriteError) as excinfo:
            NewOrderSingle(symbol=symbol)

        assert str(excinfo.value) == expected
        assert excinfo.value.tag == 55

    def test_a_raw_message_with_keywords_raises(self):
        expected = "NewOrderSingle\\(\\) takes a raw object or keywords, not both"

        with pytest.raises(TypeError, match=expected):
            NewOrderSingle(order(), symbol=None)


class TestComponent:
    def test_reads_from_a_raw_message(self):
        raw = order()

        assert Instrument(raw).raw is raw

    def test_reads_from_a_scope(self):
        scope = parties()[0]

        assert Instrument(scope).raw is scope

    def test_from_raw_returns_the_subclass(self):
        assert type(Instrument.from_raw(order())) is Instrument

    def test_the_repr_shows_only_the_fields_it_declares(self):
        assert repr(Instrument(order())) == "Instrument(55=ACME)"

    def test_the_repr_shows_the_fields_of_its_groups(self):
        raw = tokenize_body("35=D|49=AL|627=1|628=HOP|55=ACME|")

        assert repr(Header(raw)) == "Header(49=AL|627=1|628=HOP)"

    def test_the_repr_of_a_view_shows_the_same_fields(self):
        raw = tokenize_body("35=D|49=AL|627=1|628=HOP|55=ACME|")

        assert repr(NewOrderSingle(raw).header) == "Header(49=AL|627=1|628=HOP)"

    def test_the_repr_stays_within_a_scope(self):
        assert repr(Instrument(parties()[1])) == "Instrument()"

    def test_any_other_object_raises(self):
        tag: Any = 55

        with pytest.raises(TypeError, match="'int' object is not a RawMessage"):
            Instrument(tag)

    def test_raw_by_keyword_raises(self):
        component: Any = Instrument

        with pytest.raises(TypeError):
            component(raw=order())


class TestGroupInstance:
    def test_keeps_its_scope(self):
        scope = parties()[0]

        assert Parties(scope).raw is scope

    def test_from_raw_returns_the_subclass(self):
        assert type(Parties.from_raw(parties()[0])) is Parties

    def test_the_repr_uses_the_qualified_name(self):
        raw = tokenize_body("35=D|627=1|628=HOP|55=ACME|")

        (hop,) = NewOrderSingle(raw).header.hops

        assert repr(hop) == "Header.Hops(628=HOP)"

    def test_a_raw_message_raises(self):
        raw: Any = order()

        with pytest.raises(TypeError):
            Parties(raw)

    def test_raw_by_keyword_raises(self):
        instance: Any = Parties

        with pytest.raises(TypeError):
            instance(raw=parties()[0])


class TestCopy:
    def test_a_copy_of_a_message_is_the_message(self):
        message = NewOrderSingle(order())

        assert copy.copy(message) is message

    def test_a_deep_copy_of_a_message_is_the_message(self):
        message = NewOrderSingle(order())

        assert copy.deepcopy(message) is message

    def test_a_copy_of_a_component_is_the_component(self):
        component = Instrument(order())

        assert copy.copy(component) is component
        assert copy.deepcopy(component) is component

    def test_a_copy_of_a_group_instance_is_the_instance(self):
        instance = Parties(parties()[0])

        assert copy.copy(instance) is instance
        assert copy.deepcopy(instance) is instance

    def test_a_deep_copy_of_a_list_keeps_its_messages(self):
        message = NewOrderSingle(order())

        (copied,) = copy.deepcopy([message])

        assert copied is message


class TestStr:
    def test_reads_text_from_a_message(self):
        assert NewOrderSingle(order()).symbol == "ACME"

    def test_reads_text_from_a_component(self):
        assert Instrument(order()).symbol == "ACME"

    def test_reads_text_from_a_group_instance(self):
        ids = [Parties(scope).party_id for scope in parties()]

        assert ids == ["AL", "BOB"]

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).text is None

    def test_a_second_read_returns_the_same_object(self):
        message = NewOrderSingle(order())

        assert message.symbol is message.symbol

    def test_invalid_utf8_raises(self):
        message = NewOrderSingle(tokenize_bytes(b"35=D|58=caf\xe9|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.text

        assert excinfo.value.tag == 58

    def test_class_access_returns_the_declaration(self):
        assert isinstance(NewOrderSingle.symbol, fields.Str)

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.symbol) == "Str(55)"

    def test_assignment_raises(self):
        message: Any = NewOrderSingle(order())

        with pytest.raises(AttributeError, match="cannot change 'symbol'"):
            message.symbol = "ACME"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Str

        with pytest.raises(TypeError):
            declaration(tag=55)

    def test_a_class_without_a_base_raises(self):
        with pytest.raises(TypeError, match="'Plain' is not a Message"):
            _ = Plain().symbol


class TestRequired:
    def test_reads_the_value(self):
        report = ExecutionReport(tokenize_body("35=8|37=VENUE-1|"))

        order_id: str = report.order_id

        assert order_id == "VENUE-1"

    def test_a_missing_field_raises(self):
        report = ExecutionReport(tokenize_body("35=8|54=1|"))

        with pytest.raises(MissingFieldError) as excinfo:
            _ = report.order_id

        assert excinfo.value.tag == 37

    def test_reads_an_enum_member(self):
        report = ExecutionReport(tokenize_body("35=8|54=1|"))

        side: Side | Unrecognized[str] = report.side

        assert side is Side.BUY

    def test_the_repr_shows_the_keyword(self):
        assert repr(ExecutionReport.order_id) == "Str(37, required=True)"
        assert repr(ExecutionReport.side) == "Str(54, Side, required=True)"

    def test_a_missing_group_raises_on_its_count_field(self):
        report = ExecutionReport(tokenize_body("35=8|37=VENUE-1|"))

        with pytest.raises(MissingFieldError) as excinfo:
            _ = report.party_ids

        assert excinfo.value.tag == 453

    def test_a_group_with_a_count_of_zero_is_empty(self):
        report = ExecutionReport(tokenize_body("35=8|453=0|"))

        assert report.party_ids == ()

    def test_the_repr_of_a_group_shows_the_keyword(self):
        assert repr(ExecutionReport.party_ids) == "Group(453, Parties, required=True)"


class TestUint:
    def test_reads_an_integer(self):
        report = ExecutionReport(tokenize_body("35=8|34=18446744073709551615|"))

        assert report.msg_seq_num == 2**64 - 1

    def test_absent_field_is_none(self):
        assert ExecutionReport(tokenize_body("35=8|")).msg_seq_num is None

    def test_a_negative_integer_raises(self):
        report = ExecutionReport(tokenize_body("35=8|34=-7|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = report.msg_seq_num

        assert excinfo.value.tag == 34


class TestInt:
    def test_reads_an_integer(self):
        message = NewOrderSingle(tokenize_body("35=D|38=200|"))

        assert message.order_qty == 200

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).order_qty is None

    def test_a_non_integer_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|38=1.5|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.order_qty

        assert excinfo.value.tag == 38

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.order_qty) == "Int(38)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Int

        with pytest.raises(TypeError):
            declaration(tag=38)


class TestDecimal:
    def test_reads_a_decimal(self):
        message = NewOrderSingle(tokenize_body("35=D|44=101.25|"))

        assert message.price == Decimal("101.25")

    def test_keeps_the_scale(self):
        message = NewOrderSingle(tokenize_body("35=D|44=1.50|"))

        assert str(message.price) == "1.50"

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).price is None

    def test_a_non_decimal_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|44=1e5|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.price

        assert excinfo.value.tag == 44

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.price) == "Decimal(44)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Decimal

        with pytest.raises(TypeError):
            declaration(tag=44)


class TestBool:
    def test_reads_y_as_true(self):
        message = NewOrderSingle(tokenize_body("35=D|43=Y|"))

        assert message.poss_dup_flag is True

    def test_reads_n_as_false(self):
        message = NewOrderSingle(tokenize_body("35=D|43=N|"))

        assert message.poss_dup_flag is False

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).poss_dup_flag is None

    def test_anything_but_y_or_n_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|43=true|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.poss_dup_flag

        assert excinfo.value.tag == 43

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.poss_dup_flag) == "Bool(43)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Bool

        with pytest.raises(TypeError):
            declaration(tag=43)


class TestBytes:
    def test_reads_bytes(self):
        message = NewOrderSingle(tokenize_body("35=D|96=abc|"))

        assert message.raw_data == b"abc"

    def test_reads_bytes_that_are_not_text(self):
        message = NewOrderSingle(tokenize_bytes(b"35=D|96=\xff\xfe|"))

        assert message.raw_data == b"\xff\xfe"

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).raw_data is None

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.raw_data) == "Bytes(96)"

    def test_the_repr_shows_the_length(self):
        assert repr(News.raw_data) == "Bytes(96, length=95)"

        required = fields.Bytes(96, length=95, required=True)
        assert repr(required) == "Bytes(96, length=95, required=True)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Bytes

        with pytest.raises(TypeError):
            declaration(tag=96)


class TestDate:
    def test_reads_a_date(self):
        message = NewOrderSingle(tokenize_body("35=D|75=20261030|"))

        assert message.trade_date == date(2026, 10, 30)

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).trade_date is None

    def test_an_invalid_date_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|75=2026-10-30|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.trade_date

        assert excinfo.value.tag == 75

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.trade_date) == "Date(75)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Date

        with pytest.raises(TypeError):
            declaration(tag=75)


class TestTime:
    def test_reads_a_time(self):
        message = NewOrderSingle(tokenize_body("35=D|273=14:29:51.123|"))

        assert message.md_entry_time == time(14, 29, 51, 123000)

    def test_truncates_to_microseconds(self):
        message = NewOrderSingle(tokenize_body("35=D|273=14:29:51.123456789|"))

        assert message.md_entry_time == time(14, 29, 51, 123456)

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).md_entry_time is None

    def test_an_invalid_time_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|273=24:00:00|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.md_entry_time

        assert excinfo.value.tag == 273

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.md_entry_time) == "Time(273)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.Time

        with pytest.raises(TypeError):
            declaration(tag=273)


class TestTimeNs:
    def test_reads_every_digit(self):
        message = NewOrderSingle(tokenize_body("35=D|273=14:29:51.123456789|"))

        assert message.md_entry_time_ns == 52_191_123_456_789

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).md_entry_time_ns is None

    def test_an_invalid_time_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|273=24:00:00|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.md_entry_time_ns

        assert excinfo.value.tag == 273

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.md_entry_time_ns) == "TimeNs(273)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.TimeNs

        with pytest.raises(TypeError):
            declaration(tag=273)


class TestUtcTimestamp:
    def test_reads_a_timestamp(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030-14:29:51.123|"))

        assert message.sending_time == datetime(
            2026, 10, 30, 14, 29, 51, 123000, tzinfo=UTC
        )

    def test_is_in_utc(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030-14:29:51|"))

        assert message.sending_time is not None
        assert message.sending_time.tzinfo is UTC

    def test_truncates_to_microseconds(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030-14:29:51.123456789|"))

        assert message.sending_time == datetime(
            2026, 10, 30, 14, 29, 51, 123456, tzinfo=UTC
        )

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).sending_time is None

    def test_an_invalid_timestamp_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.sending_time

        assert excinfo.value.tag == 52

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.sending_time) == "UtcTimestamp(52)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.UtcTimestamp

        with pytest.raises(TypeError):
            declaration(tag=52)


class TestUtcTimestampNs:
    def test_reads_every_digit(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030-14:29:51.123456789|"))

        assert message.sending_time_ns == 1_793_370_591_123_456_789

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).sending_time_ns is None

    def test_an_invalid_timestamp_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|52=20261030|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.sending_time_ns

        assert excinfo.value.tag == 52

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.sending_time_ns) == "UtcTimestampNs(52)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.UtcTimestampNs

        with pytest.raises(TypeError):
            declaration(tag=52)


class TestMonthYear:
    def test_reads_a_month(self):
        message = NewOrderSingle(tokenize_body("35=D|200=202612|"))

        assert message.maturity_month_year == refix.MonthYear(2026, 12)

    def test_reads_a_day(self):
        message = NewOrderSingle(tokenize_body("35=D|200=20261218|"))

        assert message.maturity_month_year == refix.MonthYear(2026, 12, day=18)

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).maturity_month_year is None

    def test_an_invalid_value_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|200=2026-12|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.maturity_month_year

        assert excinfo.value.tag == 200

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.maturity_month_year) == "MonthYear(200)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.MonthYear

        with pytest.raises(TypeError):
            declaration(tag=200)


class TestMultipleValues:
    def test_reads_values_in_wire_order(self):
        message = NewOrderSingle(tokenize_body("35=D|18=1 6 1|"))

        assert message.exec_inst == ("1", "6", "1")

    def test_reads_a_single_value(self):
        message = NewOrderSingle(tokenize_body("35=D|18=G|"))

        assert message.exec_inst == ("G",)

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).exec_inst is None

    def test_a_double_space_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|18=1  6|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.exec_inst

        assert excinfo.value.tag == 18

    def test_the_repr_shows_the_tag(self):
        assert repr(NewOrderSingle.exec_inst) == "MultipleValues(18)"

    def test_tag_by_keyword_raises(self):
        declaration: Any = fields.MultipleValues

        with pytest.raises(TypeError):
            declaration(tag=18)


class TestCodedStr:
    def test_reads_a_member(self):
        message = NewOrderSingle(tokenize_body("35=D|54=1|"))

        assert message.side is Side.BUY

    def test_an_unlisted_value_is_unrecognized(self):
        message = NewOrderSingle(tokenize_body("35=D|54=X|"))

        assert message.side == Unrecognized("X")

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).side is None

    def test_the_missing_hook_of_the_enum_is_not_used(self):
        class Lenient(enum.StrEnum):
            BUY = "B"

            @classmethod
            def _missing_(cls, value: object) -> "Lenient":
                return cls.BUY

        class Order(fields.Message):
            side = fields.Str(54, Lenient)

        message = Order(tokenize_body("35=D|54=b|"))

        assert message.side == Unrecognized("b")

    def test_the_repr_shows_the_enum(self):
        assert repr(NewOrderSingle.side) == "Str(54, Side)"

    def test_an_int_enum_raises(self):
        declaration: Any = fields.Str

        with pytest.raises(TypeError, match="'PartyRole' is not a subclass of StrEnum"):
            declaration(54, PartyRole)

    def test_a_plain_enum_raises(self):
        class Plain(enum.Enum):
            BUY = "1"

        declaration: Any = fields.Str

        with pytest.raises(TypeError, match="is not a subclass of StrEnum"):
            declaration(54, Plain)

    def test_anything_but_a_class_raises(self):
        declaration: Any = fields.Str

        with pytest.raises(TypeError):
            declaration(54, "Side")

    def test_the_enum_by_keyword_raises(self):
        declaration: Any = fields.Str

        with pytest.raises(TypeError):
            declaration(54, enum=Side)


class TestCodedInt:
    def test_reads_a_member(self):
        message = NewOrderSingle(tokenize_body("35=D|452=3|"))

        assert message.party_role is PartyRole.CLIENT_ID

    def test_an_unlisted_value_is_unrecognized(self):
        message = NewOrderSingle(tokenize_body("35=D|452=99|"))

        assert message.party_role == Unrecognized(99)

    def test_absent_field_is_none(self):
        assert NewOrderSingle(tokenize_body("35=D|")).party_role is None

    def test_a_non_integer_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|452=A|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.party_role

        assert excinfo.value.tag == 452

    def test_the_repr_shows_the_enum(self):
        assert repr(NewOrderSingle.party_role) == "Int(452, PartyRole)"

    def test_a_str_enum_raises(self):
        declaration: Any = fields.Int

        with pytest.raises(TypeError, match="'Side' is not a subclass of IntEnum"):
            declaration(452, Side)

    def test_the_enum_by_keyword_raises(self):
        declaration: Any = fields.Int

        with pytest.raises(TypeError):
            declaration(452, enum=PartyRole)


class TestCodedMultipleValues:
    def test_reads_members_in_wire_order(self):
        message = NewOrderSingle(tokenize_body("35=D|276=B A B|"))

        assert message.quote_condition == (
            QuoteCondition.CLOSED,
            QuoteCondition.OPEN,
            QuoteCondition.CLOSED,
        )

    def test_an_unlisted_value_is_unrecognized(self):
        message = NewOrderSingle(tokenize_body("35=D|276=A Z|"))

        assert message.quote_condition == (QuoteCondition.OPEN, Unrecognized("Z"))

    def test_absent_field_is_none(self):
        assert NewOrderSingle(order()).quote_condition is None

    def test_a_double_space_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|276=A  B|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.quote_condition

        assert excinfo.value.tag == 276

    def test_the_repr_shows_the_enum(self):
        expected = "MultipleValues(276, QuoteCondition)"

        assert repr(NewOrderSingle.quote_condition) == expected

    def test_an_int_enum_raises(self):
        declaration: Any = fields.MultipleValues

        with pytest.raises(TypeError, match="'PartyRole' is not a subclass of StrEnum"):
            declaration(276, PartyRole)

    def test_the_enum_by_keyword_raises(self):
        declaration: Any = fields.MultipleValues

        with pytest.raises(TypeError):
            declaration(276, enum=QuoteCondition)


class TestGroup:
    def test_reads_each_instance(self):
        parties = NewOrderSingle(order()).party_ids

        assert [type(party) for party in parties] == [Parties] * 2
        assert [party.party_id for party in parties] == ["AL", "BOB"]

    def test_absent_group_is_empty(self):
        assert NewOrderSingle(tokenize_body("35=D|55=ACME|")).party_ids == ()

    def test_a_count_of_zero_is_empty(self):
        assert NewOrderSingle(tokenize_body("35=D|453=0|55=ACME|")).party_ids == ()

    def test_reads_a_group_in_a_group(self):
        raw = tokenize_body(
            "35=D|453=2|448=AL|802=2|523=desk|523=floor|448=BOB|55=ACME|"
        )

        first, second = NewOrderSingle(raw).party_ids

        assert [sub.party_sub_id for sub in first.party_sub_ids] == ["desk", "floor"]
        assert second.party_sub_ids == ()

    def test_ends_at_a_field_of_the_message(self):
        raw = tokenize_body("35=D|453=1|448=AL|55=ACME|")

        (party,) = NewOrderSingle(raw).party_ids

        assert str(party.raw) == "448=AL"

    def test_an_undeclared_tag_stays_in_the_instance(self):
        raw = tokenize_body("35=D|453=1|448=AL|9001=x|55=ACME|")

        (party,) = NewOrderSingle(raw).party_ids

        assert str(party.raw) == "448=AL|9001=x"

    def test_ends_at_a_field_a_subclass_declares(self):
        raw = tokenize_body("35=D|453=1|448=AL|9001=x|55=ACME|")

        (party,) = CustomOrder(raw).party_ids

        assert str(party.raw) == "448=AL"

    def test_a_wrong_count_raises(self):
        message = NewOrderSingle(tokenize_body("35=D|453=3|448=AL|448=BOB|55=ACME|"))

        with pytest.raises(InvalidValueError) as excinfo:
            _ = message.party_ids

        assert excinfo.value.tag == 453

    def test_a_second_read_returns_the_same_object(self):
        message = NewOrderSingle(order())

        assert message.party_ids is message.party_ids

    def test_class_access_returns_the_declaration(self):
        assert isinstance(NewOrderSingle.party_ids, fields.Group)

    def test_the_repr_shows_the_tag_and_the_instance_class(self):
        assert repr(NewOrderSingle.party_ids) == "Group(453, Parties)"

    def test_a_class_that_is_not_a_group_instance_raises(self):
        declaration: Any = fields.Group

        with pytest.raises(
            TypeError, match="'Instrument' is not a subclass of GroupInstance"
        ):
            declaration(453, Instrument)

    def test_an_instance_class_without_fields_raises(self):
        message = EmptyHolder(order())

        with pytest.raises(TypeError, match="'Empty' declares no fields"):
            _ = message.empties

    def test_the_instance_class_by_keyword_raises(self):
        declaration: Any = fields.Group

        with pytest.raises(TypeError):
            declaration(453, instance=Parties)

    def test_a_class_without_a_base_raises(self):
        with pytest.raises(TypeError, match="'Plain' is not a Message"):
            _ = Plain().party_ids


class TestView:
    def test_reads_a_field_of_its_owner(self):
        message = NewOrderSingle(tokenize_body("35=D|49=AL|55=ACME|"))

        assert message.header.sender_comp_id == "AL"

    def test_is_an_object_of_the_component_class(self):
        assert type(NewOrderSingle(order()).header) is Header

    def test_reads_from_what_its_owner_reads_from(self):
        message = NewOrderSingle(order())

        assert message.header.raw is message.raw

    def test_a_second_read_returns_the_same_object(self):
        message = NewOrderSingle(order())

        assert message.header is message.header

    def test_a_group_in_a_view_ends_at_a_field_of_the_owner(self):
        raw = tokenize_body("35=D|627=1|628=HOP|55=ACME|")

        (hop,) = NewOrderSingle(raw).header.hops

        assert str(hop.raw) == "628=HOP"

    def test_a_group_in_a_view_of_a_view_ends_at_a_field_of_the_owner(self):
        class Routing(fields.Component):
            header = fields.View(Header)

        class Routed(fields.Message):
            routing = fields.View(Routing)
            symbol = fields.Str(55)

        raw = tokenize_body("35=D|627=1|628=HOP|55=ACME|")

        (hop,) = Routed(raw).routing.header.hops

        assert str(hop.raw) == "628=HOP"

    def test_a_group_in_a_component_made_directly_ends_at_its_own_fields(self):
        raw = tokenize_body("35=D|627=1|628=HOP|55=ACME|49=AL|")

        (hop,) = Header(raw).hops

        assert str(hop.raw) == "628=HOP|55=ACME"

    def test_a_group_ends_at_a_field_of_a_view(self):
        raw = tokenize_body("35=D|453=1|448=AL|93=3|89=abc|")

        (party,) = NewOrderSingle(raw).party_ids

        assert str(party.raw) == "448=AL"

    def test_a_group_instance_starts_at_the_first_field_of_its_view(self):
        raw = tokenize_body("35=D|711=2|311=ACME|309=XS1|311=INIT|55=ACME|")

        underlyings = NewOrderSingle(raw).underlyings

        symbols = [
            underlying.underlying_instrument.underlying_symbol
            for underlying in underlyings
        ]
        assert symbols == ["ACME", "INIT"]
        assert [str(underlying.raw) for underlying in underlyings] == [
            "311=ACME|309=XS1",
            "311=INIT",
        ]

    def test_class_access_returns_the_declaration(self):
        assert isinstance(NewOrderSingle.header, fields.View)

    def test_the_repr_shows_the_component_class(self):
        assert repr(NewOrderSingle.header) == "View(Header)"

    def test_a_class_that_is_not_a_component_raises(self):
        declaration: Any = fields.View

        with pytest.raises(TypeError, match="'Empty' is not a subclass of Component"):
            declaration(Empty)

    def test_the_component_class_by_keyword_raises(self):
        declaration: Any = fields.View

        with pytest.raises(TypeError):
            declaration(component=Header)

    def test_a_class_without_a_base_raises(self):
        with pytest.raises(TypeError, match="'Plain' is not a Message"):
            _ = Plain().header
