use crate::writer::value;
use pyo3::exceptions::PyValueError;
use pyo3::types::PyAnyMethods;
use pyo3::{Bound, PyAny, PyResult, pyclass, pymethods};
use refix_message::{Time as CoreTime, UtcTimestamp as CoreUtcTimestamp};

/// A UTC timestamp and the number of digits its fraction is written with.
///
/// Takes a `datetime` with a time zone and a precision from 0 to 9. Digits past
/// the precision are cut, not rounded. Two are equal when the instant is equal,
/// whatever the precision.
#[pyclass(frozen, eq, hash, module = "refix.values")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct UtcTimestamp(CoreUtcTimestamp);

impl UtcTimestamp {
    pub(crate) fn core(&self) -> CoreUtcTimestamp {
        self.0
    }
}

impl From<CoreUtcTimestamp> for UtcTimestamp {
    fn from(stamp: CoreUtcTimestamp) -> Self {
        Self(stamp)
    }
}

#[pymethods]
impl UtcTimestamp {
    #[new]
    #[pyo3(signature = (value, precision, /))]
    fn new(value: &Bound<'_, PyAny>, precision: u8) -> PyResult<Self> {
        value::utc_timestamp(value, precision)
            .map(Self)
            .map_err(|refused| refused.by_constructor("UtcTimestamp"))
    }

    /// Return the timestamp `ns` nanoseconds after 1970 in UTC.
    #[staticmethod]
    #[pyo3(signature = (ns, precision, /))]
    fn from_ns(ns: i64, precision: u8) -> PyResult<Self> {
        let precision = value::time_precision(precision)?;
        Ok(Self(CoreUtcTimestamp::new(ns, precision)))
    }

    /// Nanoseconds since 1970 in UTC.
    #[getter]
    fn ns(&self) -> i64 {
        self.0.unix_nanos()
    }

    /// The number of digits in the fraction.
    #[getter]
    fn precision(&self) -> u8 {
        self.0.precision().fraction_digits()
    }

    fn __repr__(&self) -> String {
        format!("UtcTimestamp.from_ns({}, {})", self.ns(), self.precision())
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<(Bound<'py, PyAny>, (i64, u8))> {
        let from_ns = slf.get_type().into_any().getattr("from_ns")?;
        let stamp = slf.get();
        Ok((from_ns, (stamp.ns(), stamp.precision())))
    }
}

/// A time of day and the number of digits its fraction is written with.
///
/// Takes a `time` with no time zone and a precision from 0 to 9. Digits past the
/// precision are cut, not rounded. Two are equal when the time is equal, whatever
/// the precision.
#[pyclass(frozen, eq, hash, module = "refix.values")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct Time(CoreTime);

impl Time {
    pub(crate) fn core(&self) -> CoreTime {
        self.0
    }
}

#[pymethods]
impl Time {
    #[new]
    #[pyo3(signature = (value, precision, /))]
    fn new(value: &Bound<'_, PyAny>, precision: u8) -> PyResult<Self> {
        value::time(value, precision)
            .map(Self)
            .map_err(|refused| refused.by_constructor("Time"))
    }

    /// Return the time `ns` nanoseconds after midnight.
    #[staticmethod]
    #[pyo3(signature = (ns, precision, /))]
    fn from_ns(ns: i64, precision: u8) -> PyResult<Self> {
        let precision = value::time_precision(precision)?;
        CoreTime::new(ns, precision)
            .map(Self)
            .ok_or_else(|| PyValueError::new_err(format!("{ns} ns is not a time of day")))
    }

    /// Nanoseconds since midnight.
    #[getter]
    fn ns(&self) -> i64 {
        self.0.nanos_since_midnight()
    }

    /// The number of digits in the fraction.
    #[getter]
    fn precision(&self) -> u8 {
        self.0.precision().fraction_digits()
    }

    fn __repr__(&self) -> String {
        format!("Time.from_ns({}, {})", self.ns(), self.precision())
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<(Bound<'py, PyAny>, (i64, u8))> {
        let from_ns = slf.get_type().into_any().getattr("from_ns")?;
        let time = slf.get();
        Ok((from_ns, (time.ns(), time.precision())))
    }
}
