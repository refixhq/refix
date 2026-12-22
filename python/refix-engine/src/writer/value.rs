use super::error::Refused;
use crate::raw::{DECIMAL_TYPE, MONTH_YEAR_TYPE};
use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::sync::PyOnceLock;
use pyo3::types::{
    PyAnyMethods, PyBool, PyDate, PyDateTime, PyInt, PyString, PyStringMethods, PyTime,
};
use pyo3::{Bound, Py, PyAny, PyErr, PyResult, intern};
use refix_message::{Date, FieldWriter, MonthYear, Tag, Time, TimePrecision, UtcTimestamp};

const NANOS_PER_SECOND: i64 = 1_000_000_000;

/// 1970-01-01 00:00:00 UTC as a `datetime`, made on first use.
static EPOCH: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// Writes `value`, a `Decimal` or an `int`, with its scale kept.
pub(crate) fn write_decimal(
    writer: &mut FieldWriter,
    tag: Tag,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    // A plain int that fits is written without its text being made first.
    if value.is_exact_instance_of::<PyInt>()
        && let Ok(number) = value.extract::<i64>()
    {
        writer.write_int(tag, number);
        return Ok(());
    }
    let text = decimal(value)?;
    Ok(writer.write_str(tag, text.to_str()?)?)
}

/// The text of `value`, a `Decimal` or an `int`, with its scale kept.
fn decimal<'py>(value: &Bound<'py, PyAny>) -> Result<Bound<'py, PyString>, Refused> {
    let py = value.py();
    let is_int = value.is_instance_of::<PyInt>() && !value.is_instance_of::<PyBool>();
    if !is_int && !value.is_instance(DECIMAL_TYPE.import(py, "decimal", "Decimal")?)? {
        return Err(Refused::wrong_type("a Decimal or an int", value));
    }
    let text = match plain_text(value)? {
        Some(text) => text,
        None => {
            // Neither form has an exponent.
            let form = if is_int {
                intern!(py, "d")
            } else {
                intern!(py, "f")
            };
            let text = value.call_method1(intern!(py, "__format__"), (form,))?;
            text.cast_into::<PyString>().map_err(PyErr::from)?
        }
    };
    let digits = text.to_str()?.trim_start_matches('-');
    if !digits.starts_with(|first: char| first.is_ascii_digit()) {
        let shown = text.to_string();
        return Err(Refused::Unwritable { shown });
    }
    Ok(text)
}

/// What `str` gives for `value`, an `int` or a `Decimal`, when that is what is written.
///
/// It is quicker than `__format__`. A subclass can give anything, and a `Decimal` far from one
/// has an exponent, so neither is taken.
fn plain_text<'py>(value: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyString>>> {
    let py = value.py();
    let decimal = DECIMAL_TYPE.import(py, "decimal", "Decimal")?;
    if !value.is_exact_instance_of::<PyInt>() && !value.is_exact_instance(decimal) {
        return Ok(None);
    }
    let text = value.str()?;
    let has_exponent = text.to_str()?.contains(['E', 'e']);
    Ok((!has_exponent).then_some(text))
}

/// `value`, a `date` that is not a `datetime`.
pub(crate) fn date(value: &Bound<'_, PyAny>) -> Result<Date, Refused> {
    if !value.is_instance_of::<PyDate>() || value.is_instance_of::<PyDateTime>() {
        return Err(Refused::wrong_type("a date", value));
    }
    let py = value.py();
    part(value, intern!(py, "year"))
        .zip(part(value, intern!(py, "month")))
        .zip(part(value, intern!(py, "day")))
        .and_then(|((year, month), day)| Date::new(year, month, day).ok())
        .ok_or_else(|| Refused::unwritable(value))
}

/// `value`, a `time` with no time zone, with `precision` digits in its fraction.
pub(crate) fn time(value: &Bound<'_, PyAny>, precision: u8) -> Result<Time, Refused> {
    if !value.is_instance_of::<PyTime>() {
        return Err(Refused::wrong_type("a time", value));
    }
    let precision = time_precision(precision)?;
    let py = value.py();
    if !value.getattr(intern!(py, "tzinfo"))?.is_none() {
        return Err(Refused::unwritable(value));
    }
    let seconds = part::<i64>(value, intern!(py, "hour"))
        .zip(part::<i64>(value, intern!(py, "minute")))
        .zip(part::<i64>(value, intern!(py, "second")))
        .map(|((hour, minute), second)| (hour * 60 + minute) * 60 + second);
    let nanos = seconds
        .zip(part::<i64>(value, intern!(py, "microsecond")))
        .map(|(seconds, microsecond)| seconds * NANOS_PER_SECOND + microsecond * 1_000);
    nanos
        .and_then(|nanos| Time::new(nanos, precision).ok())
        .ok_or_else(|| Refused::unwritable(value))
}

/// `value`, a `datetime` with a time zone, with `precision` digits in its fraction.
pub(crate) fn utc_timestamp(
    value: &Bound<'_, PyAny>,
    precision: u8,
) -> Result<UtcTimestamp, Refused> {
    if !value.is_instance_of::<PyDateTime>() {
        return Err(Refused::wrong_type("a datetime", value));
    }
    let precision = time_precision(precision)?;
    let nanos = unix_nanos(value)?.ok_or_else(|| Refused::unwritable(value))?;
    Ok(UtcTimestamp::new(nanos, precision))
}

/// `value`, a `refix.MonthYear` that names a real month, day or week.
pub(crate) fn month_year(value: &Bound<'_, PyAny>) -> Result<MonthYear, Refused> {
    let py = value.py();
    let class = MONTH_YEAR_TYPE.import(py, "refix.values", "MonthYear")?;
    if !value.is_instance(class)? {
        return Err(Refused::wrong_type("a MonthYear", value));
    }
    let day = part::<Option<u8>>(value, intern!(py, "day"));
    let week = part::<Option<u8>>(value, intern!(py, "week"));
    part(value, intern!(py, "year"))
        .zip(part(value, intern!(py, "month")))
        .zip(day.zip(week))
        .and_then(|((year, month), day_and_week)| match day_and_week {
            (None, None) => MonthYear::new(year, month).ok(),
            (Some(day), None) => MonthYear::with_day(year, month, day).ok(),
            (None, Some(week)) => MonthYear::with_week(year, month, week).ok(),
            (Some(_), Some(_)) => None,
        })
        .ok_or_else(|| Refused::unwritable(value))
}

pub(crate) fn time_precision(digits: u8) -> PyResult<TimePrecision> {
    TimePrecision::from_fraction_digits(digits)
        .ok_or_else(|| PyValueError::new_err("precision must be from 0 to 9 digits"))
}

/// The attribute `name` of `value`, when it is there and fits the type.
fn part<'py, T: FromPyObjectOwned<'py>>(
    value: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> Option<T> {
    value.getattr(name).ok()?.extract().ok()
}

/// Nanoseconds from 1970 to `value`, a `datetime`.
///
/// `None` without a time zone or when the count does not fit.
fn unix_nanos(value: &Bound<'_, PyAny>) -> PyResult<Option<i64>> {
    let py = value.py();
    let epoch = EPOCH.get_or_try_init(py, || -> PyResult<Py<PyAny>> {
        let datetime = py.import("datetime")?;
        let utc = datetime.getattr("timezone")?.getattr("utc")?;
        let epoch = datetime
            .getattr("datetime")?
            .call1((1970, 1, 1, 0, 0, 0, 0, utc))?;
        Ok(epoch.unbind())
    })?;
    let since = match value.sub(epoch.bind(py)) {
        Ok(since) => since,
        // Python refuses to subtract when `value` has no time zone.
        Err(error) if error.is_instance_of::<PyTypeError>(py) => return Ok(None),
        Err(error) => return Err(error),
    };
    let days: i64 = since.getattr(intern!(py, "days"))?.extract()?;
    let seconds: i64 = since.getattr(intern!(py, "seconds"))?.extract()?;
    let microseconds: i64 = since.getattr(intern!(py, "microseconds"))?.extract()?;
    Ok((days * 86_400 + seconds)
        .checked_mul(NANOS_PER_SECOND)
        .and_then(|nanos| nanos.checked_add(microseconds * 1_000)))
}
