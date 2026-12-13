import builtins
import decimal
import enum
from collections.abc import Sequence
from datetime import date, datetime, time
from typing import Any, Literal, Never, Self, overload

from refix import values
from refix.enums import Unrecognized
from refix.errors import GarbledReason

class RawMessage:
    @property
    def bytes(self) -> builtins.bytes: ...
    def get(self, tag: int) -> builtins.bytes | None: ...
    def get_str(self, tag: int) -> str | None: ...
    def get_int(self, tag: int) -> int | None: ...
    def get_uint(self, tag: int) -> int | None: ...
    def get_bool(self, tag: int) -> bool | None: ...
    def get_decimal(self, tag: int) -> decimal.Decimal | None: ...
    def get_utc_timestamp(self, tag: int) -> datetime | None: ...
    def get_utc_timestamp_ns(self, tag: int) -> int | None: ...
    def get_date(self, tag: int) -> date | None: ...
    def get_time(self, tag: int) -> time | None: ...
    def get_time_ns(self, tag: int) -> int | None: ...
    def get_month_year(self, tag: int) -> values.MonthYear | None: ...
    def get_multiple_values(self, tag: int) -> tuple[str, ...] | None: ...
    def get_group(
        self, table: GroupTable, known: KnownTags
    ) -> tuple[Scope, ...] | None: ...
    def entries(self) -> list[tuple[int, builtins.bytes]]: ...

class Scope:
    def get(self, tag: int) -> builtins.bytes | None: ...
    def get_str(self, tag: int) -> str | None: ...
    def get_int(self, tag: int) -> int | None: ...
    def get_uint(self, tag: int) -> int | None: ...
    def get_bool(self, tag: int) -> bool | None: ...
    def get_decimal(self, tag: int) -> decimal.Decimal | None: ...
    def get_utc_timestamp(self, tag: int) -> datetime | None: ...
    def get_utc_timestamp_ns(self, tag: int) -> int | None: ...
    def get_date(self, tag: int) -> date | None: ...
    def get_time(self, tag: int) -> time | None: ...
    def get_time_ns(self, tag: int) -> int | None: ...
    def get_month_year(self, tag: int) -> values.MonthYear | None: ...
    def get_multiple_values(self, tag: int) -> tuple[str, ...] | None: ...
    def get_group(
        self, table: GroupTable, known: KnownTags
    ) -> tuple[Scope, ...] | None: ...

class GroupTable:
    def __init__(
        self,
        count_tag: int,
        delimiter: int,
        members: Sequence[int],
        nested: Sequence[GroupTable],
    ) -> None: ...

class KnownTags:
    def __init__(self, tags: Sequence[int]) -> None: ...

class Dialect:
    def __init__(self, *, extra_length_tags: Sequence[int] = ...) -> None: ...

class Tokenizer:
    def __init__(self, dialect: Dialect | None = None) -> None: ...
    def tokenize(self, data: bytes) -> RawMessage: ...

class Message:
    def __init__(self, raw: RawMessage | None = None, /, **keywords: Any) -> None: ...
    @classmethod
    def from_raw(cls, raw: RawMessage, /) -> Self: ...
    @property
    def raw(self) -> RawMessage: ...

class Component:
    def __init__(
        self, raw: RawMessage | Scope | None = None, /, **keywords: Any
    ) -> None: ...
    @classmethod
    def from_raw(cls, raw: RawMessage | Scope, /) -> Self: ...
    @property
    def raw(self) -> RawMessage | Scope: ...

class GroupInstance:
    def __init__(self, raw: Scope | None = None, /, **keywords: Any) -> None: ...
    @classmethod
    def from_raw(cls, raw: Scope, /) -> Self: ...
    @property
    def raw(self) -> Scope: ...

class Group[I: GroupInstance](_Field[tuple[I, ...]]):
    def __init__(
        self, tag: int, instance: type[I], /, *, required: bool = False
    ) -> None: ...

class View[C: Component]:
    def __init__(self, component: type[C], /) -> None: ...
    @overload
    def __get__(self, obj: None, owner: type, /) -> Self: ...
    @overload
    def __get__(self, obj: object, owner: type, /) -> C: ...
    def __set__(self, obj: object, value: Never, /) -> None: ...

class Str[T](_Field[T]):
    @overload
    def __init__(
        self: Str[str | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Str[str], tag: int, /, *, required: Literal[True]) -> None: ...
    @overload
    def __init__[E: enum.StrEnum](
        self: Str[E | Unrecognized[str] | None],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__[E: enum.StrEnum](
        self: Str[E | Unrecognized[str]],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[True],
    ) -> None: ...

class Int[T](_Field[T]):
    @overload
    def __init__(
        self: Int[int | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Int[int], tag: int, /, *, required: Literal[True]) -> None: ...
    @overload
    def __init__[E: enum.IntEnum](
        self: Int[E | Unrecognized[int] | None],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__[E: enum.IntEnum](
        self: Int[E | Unrecognized[int]],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[True],
    ) -> None: ...

class Uint[T](_Field[T]):
    @overload
    def __init__(
        self: Uint[int | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Uint[int], tag: int, /, *, required: Literal[True]) -> None: ...

class Decimal[T](_Field[T]):
    @overload
    def __init__(
        self: Decimal[decimal.Decimal | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: Decimal[decimal.Decimal], tag: int, /, *, required: Literal[True]
    ) -> None: ...

class Bool[T](_Field[T]):
    @overload
    def __init__(
        self: Bool[bool | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Bool[bool], tag: int, /, *, required: Literal[True]) -> None: ...

class Bytes[T](_Field[T]):
    @overload
    def __init__(
        self: Bytes[bytes | None],
        tag: int,
        /,
        *,
        length: int | None = None,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: Bytes[bytes],
        tag: int,
        /,
        *,
        length: int | None = None,
        required: Literal[True],
    ) -> None: ...

class Date[T](_Field[T]):
    @overload
    def __init__(
        self: Date[date | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Date[date], tag: int, /, *, required: Literal[True]) -> None: ...

class Time[T](_Field[T]):
    @overload
    def __init__(
        self: Time[time | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(self: Time[time], tag: int, /, *, required: Literal[True]) -> None: ...

class TimeNs[T](_Field[T]):
    @overload
    def __init__(
        self: TimeNs[int | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: TimeNs[int], tag: int, /, *, required: Literal[True]
    ) -> None: ...

class UtcTimestamp[T](_Field[T]):
    @overload
    def __init__(
        self: UtcTimestamp[datetime | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: UtcTimestamp[datetime], tag: int, /, *, required: Literal[True]
    ) -> None: ...

class UtcTimestampNs[T](_Field[T]):
    @overload
    def __init__(
        self: UtcTimestampNs[int | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: UtcTimestampNs[int], tag: int, /, *, required: Literal[True]
    ) -> None: ...

class MonthYear[T](_Field[T]):
    @overload
    def __init__(
        self: MonthYear[values.MonthYear | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: MonthYear[values.MonthYear], tag: int, /, *, required: Literal[True]
    ) -> None: ...

class MultipleValues[T](_Field[T]):
    @overload
    def __init__(
        self: MultipleValues[tuple[str, ...] | None],
        tag: int,
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__(
        self: MultipleValues[tuple[str, ...]], tag: int, /, *, required: Literal[True]
    ) -> None: ...
    @overload
    def __init__[E: enum.StrEnum](
        self: MultipleValues[tuple[E | Unrecognized[str], ...] | None],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[False] = False,
    ) -> None: ...
    @overload
    def __init__[E: enum.StrEnum](
        self: MultipleValues[tuple[E | Unrecognized[str], ...]],
        tag: int,
        enum: type[E],
        /,
        *,
        required: Literal[True],
    ) -> None: ...

class _Field[T]:
    @overload
    def __get__(self, obj: None, owner: type, /) -> Self: ...
    @overload
    def __get__(self, obj: object, owner: type, /) -> T: ...
    def __set__(self, obj: object, value: Never, /) -> None: ...

class FieldWriter:
    def __init__(self) -> None: ...
    def write(self, tag: int, value: bytes) -> None: ...
    def write_str(self, tag: int, value: str) -> None: ...
    def write_int(self, tag: int, value: int) -> None: ...
    def write_uint(self, tag: int, value: int) -> None: ...
    def write_bool(self, tag: int, value: bool) -> None: ...
    def write_decimal(self, tag: int, value: decimal.Decimal | int) -> None: ...
    def write_date(self, tag: int, value: date) -> None: ...
    def write_time(self, tag: int, value: time, *, precision: int = 3) -> None: ...
    def write_time_ns(self, tag: int, value: int, *, precision: int = 9) -> None: ...
    def write_utc_timestamp(
        self, tag: int, value: datetime, *, precision: int = 3
    ) -> None: ...
    def write_utc_timestamp_ns(
        self, tag: int, value: int, *, precision: int = 9
    ) -> None: ...
    def write_month_year(self, tag: int, value: values.MonthYear) -> None: ...
    def write_data(self, length_tag: int, tag: int, value: bytes) -> None: ...
    def copy_fields(self, fields: RawMessage) -> None: ...
    def finish(self) -> RawMessage: ...

class Garble:
    @property
    def bytes(self) -> builtins.bytes: ...
    @property
    def reason(self) -> GarbledReason: ...

class MessageStream:
    def __init__(self, dialect: Dialect | None = None) -> None: ...
    def feed(self, data: bytes) -> None: ...
    def next_message(self) -> RawMessage | Garble | None: ...

class LogReader:
    def __init__(
        self, dialect: Dialect | None = None, separator: int | None = None
    ) -> None: ...
    def feed(self, data: bytes) -> None: ...
    def next_record(self) -> tuple[bytes, RawMessage, list[str]] | None: ...
    def finish(self) -> list[tuple[bytes, RawMessage, list[str]]]: ...

MALFORMED_TAG: int

class SessionFields:
    def __init__(
        self,
        *,
        sender_comp_id: str,
        target_comp_id: str,
        msg_seq_num: int,
        sending_time: datetime | values.UtcTimestamp,
        orig_sending_time: datetime | values.UtcTimestamp | None = None,
        last_msg_seq_num_processed: int | None = None,
    ) -> None: ...
    @property
    def sender_comp_id(self) -> str: ...
    @property
    def target_comp_id(self) -> str: ...
    @property
    def msg_seq_num(self) -> int: ...
    @property
    def sending_time(self) -> values.UtcTimestamp: ...
    @property
    def orig_sending_time(self) -> values.UtcTimestamp | None: ...
    @property
    def last_msg_seq_num_processed(self) -> int | None: ...

def frame(
    begin_string: str, session_fields: SessionFields, message: Message
) -> RawMessage: ...
def frame_raw(
    begin_string: str, msg_type: str, session_fields: RawMessage, fields: RawMessage
) -> RawMessage: ...
def version() -> str: ...
