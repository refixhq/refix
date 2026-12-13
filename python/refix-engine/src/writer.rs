mod error;
mod session_fields;
pub(crate) mod value;

use crate::fields::{self, Message};
use crate::raw::RawMessage;
pub(crate) use error::Refused;
use error::{WriteError, to_py_err};
use pyo3::types::{PyAnyMethods, PyBool, PyString, PyStringMethods};
use pyo3::{Bound, PyAny, PyResult, intern, pyclass, pyfunction, pymethods};
use refix_message::{
    FieldWriter as CoreFieldWriter, Outbound, RawMessage as CoreRawMessage, Tag, Time,
    UtcTimestamp, frame as core_frame, frame_raw as core_frame_raw,
};
pub(crate) use session_fields::SessionFields;
use std::borrow::Cow;
use value::time_precision;

/// Writes fields and gives them back as a `RawMessage`.
///
/// The fields are written in the order of the calls. A value that cannot be
/// written raises `WriteError`, and nothing is written for it.
#[pyclass(module = "refix._core")]
#[derive(Default)]
pub(crate) struct FieldWriter(CoreFieldWriter);

#[pymethods]
impl FieldWriter {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// Write a field with `value` as its bytes.
    ///
    /// An empty value and a value that holds the separator raise `WriteError`.
    fn write(&mut self, tag: u32, value: &[u8]) -> PyResult<()> {
        self.0.write(Tag(tag), value).map_err(to_py_err)
    }

    /// Write a field with `value` as its text.
    ///
    /// An empty value and a value that holds the separator raise `WriteError`.
    fn write_str(&mut self, tag: u32, value: &str) -> PyResult<()> {
        self.0.write_str(Tag(tag), value).map_err(to_py_err)
    }

    /// Write a field with `value` as an integer.
    ///
    /// A `bool` raises `TypeError`, as `write_bool` is the method for it.
    fn write_int(&mut self, tag: u32, value: &Bound<'_, PyAny>) -> PyResult<()> {
        if value.is_instance_of::<PyBool>() {
            return Err(Refused::wrong_type("an int", value).by_method("write_int", tag));
        }
        self.0.write_int(Tag(tag), value.extract()?);
        Ok(())
    }

    /// Write a field with `value` as a non-negative integer.
    ///
    /// A `bool` raises `TypeError`, as `write_bool` is the method for it.
    fn write_uint(&mut self, tag: u32, value: &Bound<'_, PyAny>) -> PyResult<()> {
        if value.is_instance_of::<PyBool>() {
            return Err(Refused::wrong_type("an int", value).by_method("write_uint", tag));
        }
        self.0.write_uint(Tag(tag), value.extract()?);
        Ok(())
    }

    /// Write a field with `Y` for `True` or `N` for `False`.
    fn write_bool(&mut self, tag: u32, value: bool) {
        self.0.write_bool(Tag(tag), value);
    }

    /// Write a field with `value` as a decimal, keeping its scale.
    ///
    /// Takes a `Decimal` or an `int`. NaN and infinity raise `WriteError`.
    fn write_decimal(&mut self, tag: u32, value: &Bound<'_, PyAny>) -> PyResult<()> {
        value::write_decimal(&mut self.0, Tag(tag), value)
            .map_err(|refused| refused.by_method("write_decimal", tag))
    }

    /// Write a field with `value` as a date, such as `20261103`.
    ///
    /// A `datetime` raises `TypeError`.
    fn write_date(&mut self, tag: u32, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let date = value::date(value).map_err(|refused| refused.by_method("write_date", tag))?;
        self.0.write_date(Tag(tag), date);
        Ok(())
    }

    /// Write a field with `value` as a time of day, such as `09:30:36.250`.
    ///
    /// The fraction has `precision` digits, from 0 to 9. Digits past it are cut,
    /// not rounded. A `time` with a time zone raises `WriteError`.
    #[pyo3(signature = (tag, value, *, precision = 3))]
    fn write_time(&mut self, tag: u32, value: &Bound<'_, PyAny>, precision: u8) -> PyResult<()> {
        let time = value::time(value, precision)
            .map_err(|refused| refused.by_method("write_time", tag))?;
        self.0.write_time(Tag(tag), time);
        Ok(())
    }

    /// Write a field with `value`, nanoseconds since midnight, as a time of day.
    ///
    /// The fraction has `precision` digits, from 0 to 9. Digits past it are cut,
    /// not rounded. A value outside a day raises `WriteError`.
    #[pyo3(signature = (tag, value, *, precision = 9))]
    fn write_time_ns(&mut self, tag: u32, value: i64, precision: u8) -> PyResult<()> {
        let time = Time::new(value, time_precision(precision)?).ok_or_else(|| {
            let message = format!("{value} ns is not a time of day, for field {tag}");
            WriteError::new_err((tag, message))
        })?;
        self.0.write_time(Tag(tag), time);
        Ok(())
    }

    /// Write a field with `value` as a UTC timestamp, such as `20261103-09:30:36.250`.
    ///
    /// Takes a `datetime` with a time zone and converts it to UTC. The fraction
    /// has `precision` digits, from 0 to 9. Digits past it are cut, not rounded.
    /// Raises `WriteError` without a time zone, and outside what nanoseconds
    /// since 1970 can hold, about 1678 to 2262.
    #[pyo3(signature = (tag, value, *, precision = 3))]
    fn write_utc_timestamp(
        &mut self,
        tag: u32,
        value: &Bound<'_, PyAny>,
        precision: u8,
    ) -> PyResult<()> {
        let stamp = value::utc_timestamp(value, precision)
            .map_err(|refused| refused.by_method("write_utc_timestamp", tag))?;
        self.0.write_utc_timestamp(Tag(tag), stamp);
        Ok(())
    }

    /// Write a field with `value`, nanoseconds since 1970 in UTC, as a UTC timestamp.
    ///
    /// The fraction has `precision` digits, from 0 to 9. Digits past it are cut,
    /// not rounded.
    #[pyo3(signature = (tag, value, *, precision = 9))]
    fn write_utc_timestamp_ns(&mut self, tag: u32, value: i64, precision: u8) -> PyResult<()> {
        let stamp = UtcTimestamp::new(value, time_precision(precision)?);
        self.0.write_utc_timestamp(Tag(tag), stamp);
        Ok(())
    }

    /// Write a field with `value` as a month and year, such as `202612`.
    ///
    /// Takes a `refix.MonthYear`. One that names no real month, day or week
    /// raises `WriteError`.
    fn write_month_year(&mut self, tag: u32, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let month_year = value::month_year(value)
            .map_err(|refused| refused.by_method("write_month_year", tag))?;
        self.0.write_month_year(Tag(tag), month_year);
        Ok(())
    }

    /// Write a data field after the length field that counts its bytes.
    ///
    /// The value may hold the separator. An empty value raises `WriteError`.
    fn write_data(&mut self, length_tag: u32, tag: u32, value: &[u8]) -> PyResult<()> {
        self.0
            .write_data(Tag(length_tag), Tag(tag), value)
            .map_err(to_py_err)
    }

    /// Copy every field of `fields`, in the same order.
    ///
    /// A first value that holds the separator raises `WriteError`.
    fn copy_fields(&mut self, fields: &Bound<'_, RawMessage>) -> PyResult<()> {
        self.0
            .copy_fields(fields.get().core().scope())
            .map_err(to_py_err)
    }

    /// Return the fields written as a message, and start again with none.
    fn finish(&mut self) -> RawMessage {
        RawMessage::new(std::mem::take(&mut self.0).finish())
    }
}

/// Return `message` framed into a whole message.
///
/// Writes BeginString (8), BodyLength (9) and MsgType (35) with the type of
/// `message`, then `session_fields` and the fields of `message`, then CheckSum
/// (10). A field in `message` that framing or a session writes raises
/// `WriteError`, and so does a CompID that is empty or holds the separator.
#[pyfunction]
pub(crate) fn frame(
    begin_string: &str,
    session_fields: &Bound<'_, SessionFields>,
    message: &Bound<'_, Message>,
) -> PyResult<RawMessage> {
    let py = message.py();
    let msg_type = message
        .get_type()
        .getattr(intern!(py, "MSG_TYPE"))?
        .cast_into::<PyString>()?;
    let fields = fields::message_fields(message)?;
    let outbound = RawOutbound {
        msg_type: msg_type.to_str()?,
        fields: fields.get().core(),
    };
    core_frame(begin_string, &session_fields.get().core(), outbound)
        .map(RawMessage::new)
        .map_err(to_py_err)
}

/// Return the fields of a message of `msg_type` framed into a whole message.
///
/// Writes BeginString (8), BodyLength (9) and MsgType (35), then
/// `session_fields` and `fields`, then CheckSum (10). One of those four fields
/// in `session_fields` or `fields` raises `WriteError`, and so does a field
/// that a session writes, such as MsgSeqNum (34), in `fields`.
#[pyfunction]
pub(crate) fn frame_raw(
    begin_string: &str,
    msg_type: &str,
    session_fields: &Bound<'_, RawMessage>,
    fields: &Bound<'_, RawMessage>,
) -> PyResult<RawMessage> {
    core_frame_raw(
        begin_string,
        msg_type,
        session_fields.get().core(),
        fields.get().core().clone(),
    )
    .map(RawMessage::new)
    .map_err(to_py_err)
}

/// A typed message's type and fields, as `frame` takes them.
struct RawOutbound<'a> {
    /// The value of MsgType (35).
    msg_type: &'a str,
    /// The fields after the session's.
    fields: &'a CoreRawMessage,
}

impl<'a> Outbound<'a> for RawOutbound<'a> {
    fn msg_type(&self) -> &'a str {
        self.msg_type
    }

    fn fields(self) -> Cow<'a, CoreRawMessage> {
        Cow::Borrowed(self.fields)
    }
}
