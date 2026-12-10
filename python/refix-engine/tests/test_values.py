import pickle
from datetime import UTC, datetime, time, timedelta, timezone
from typing import Any

import pytest
from refix import MonthYear, values


class TestMonthYear:
    def test_equal_values_are_equal_and_hash_alike(self):
        assert MonthYear(2026, 12, day=18) == MonthYear(2026, 12, day=18)
        assert hash(MonthYear(2026, 12, day=18)) == hash(MonthYear(2026, 12, day=18))

    def test_tells_the_forms_apart(self):
        assert MonthYear(2026, 12) != MonthYear(2026, 12, day=1)
        assert MonthYear(2026, 12, day=1) != MonthYear(2026, 12, week=1)

    def test_pickles(self):
        value = MonthYear(2026, 12, week=3)
        assert pickle.loads(pickle.dumps(value)) == value


NOW = datetime(2026, 12, 1, 9, 30, 36, 120450, tzinfo=UTC)
NOW_NS = 1_796_117_436_120_450_000


class TestUtcTimestamp:
    def test_holds_a_datetime_as_nanoseconds(self):
        stamp = values.UtcTimestamp(NOW, 6)

        assert stamp.ns == NOW_NS
        assert stamp.precision == 6

    def test_another_time_zone_is_the_same_instant(self):
        paris = NOW.astimezone(timezone(timedelta(hours=1)))

        assert values.UtcTimestamp(paris, 6).ns == NOW_NS

    def test_holds_nanoseconds(self):
        stamp = values.UtcTimestamp.from_ns(NOW_NS + 789, 9)

        assert stamp.ns == NOW_NS + 789
        assert stamp.precision == 9

    def test_equal_instants_are_equal_whatever_the_precision(self):
        assert values.UtcTimestamp(NOW, 3) == values.UtcTimestamp.from_ns(NOW_NS, 9)
        assert hash(values.UtcTimestamp(NOW, 3)) == hash(values.UtcTimestamp(NOW, 6))
        assert values.UtcTimestamp(NOW, 6) != values.UtcTimestamp.from_ns(NOW_NS + 1, 9)

    def test_the_repr_shows_how_to_make_it(self):
        stamp = values.UtcTimestamp(NOW, 6)

        assert repr(stamp) == "UtcTimestamp.from_ns(1796117436120450000, 6)"

    def test_pickles_with_its_precision(self):
        stamp = pickle.loads(pickle.dumps(values.UtcTimestamp(NOW, 6)))

        assert stamp == values.UtcTimestamp(NOW, 6)
        assert stamp.precision == 6

    def test_a_datetime_without_a_time_zone_raises(self):
        naive = datetime(2026, 12, 1, 9, 30)  # noqa: DTZ001

        with pytest.raises(ValueError, match="cannot take datetime.datetime"):
            values.UtcTimestamp(naive, 3)

    def test_an_integer_is_only_taken_as_nanoseconds(self):
        constructor: Any = values.UtcTimestamp

        with pytest.raises(TypeError) as excinfo:
            constructor(NOW_NS, 9)

        assert str(excinfo.value) == "UtcTimestamp() takes a datetime, not int"

    @pytest.mark.parametrize("precision", [-1, 10])
    def test_a_precision_outside_0_to_9_raises(self, precision: int):
        with pytest.raises((ValueError, OverflowError)):
            values.UtcTimestamp(NOW, precision)
        with pytest.raises((ValueError, OverflowError)):
            values.UtcTimestamp.from_ns(NOW_NS, precision)


AT = time(9, 30, 36, 120450)
AT_NS = 34_236_120_450_000


class TestTime:
    def test_holds_a_time_as_nanoseconds(self):
        at = values.Time(AT, 6)

        assert at.ns == AT_NS
        assert at.precision == 6

    def test_holds_nanoseconds(self):
        at = values.Time.from_ns(AT_NS + 789, 9)

        assert at.ns == AT_NS + 789
        assert at.precision == 9

    def test_equal_times_are_equal_whatever_the_precision(self):
        assert values.Time(AT, 3) == values.Time.from_ns(AT_NS, 9)
        assert hash(values.Time(AT, 3)) == hash(values.Time(AT, 6))
        assert values.Time(AT, 6) != values.Time.from_ns(AT_NS + 1, 9)

    def test_the_repr_shows_how_to_make_it(self):
        assert repr(values.Time(AT, 6)) == "Time.from_ns(34236120450000, 6)"

    def test_pickles_with_its_precision(self):
        at = pickle.loads(pickle.dumps(values.Time(AT, 6)))

        assert at == values.Time(AT, 6)
        assert at.precision == 6

    def test_a_time_with_a_time_zone_raises(self):
        with pytest.raises(ValueError, match="cannot take datetime.time"):
            values.Time(AT.replace(tzinfo=UTC), 3)

    def test_an_integer_is_only_taken_as_nanoseconds(self):
        constructor: Any = values.Time

        with pytest.raises(TypeError) as excinfo:
            constructor(AT_NS, 9)

        assert str(excinfo.value) == "Time() takes a time, not int"

    # A day with a leap second has 86,401 seconds.
    @pytest.mark.parametrize("ns", [-1, 86_401_000_000_000])
    def test_nanoseconds_outside_a_day_raise(self, ns: int):
        with pytest.raises(ValueError, match=f"{ns} ns is not a time of day"):
            values.Time.from_ns(ns, 9)

    def test_a_precision_outside_0_to_9_raises(self):
        with pytest.raises(ValueError, match="precision must be from 0 to 9 digits"):
            values.Time(AT, 10)
