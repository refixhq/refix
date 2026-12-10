use super::Fields;
use super::attribute::Attribute;
use super::coded::Coded;
use crate::raw;
use pyo3::types::{PyAnyMethods, PyString, PyTuple, PyTupleMethods, PyType, PyTypeMethods};
use pyo3::{
    Bound, IntoPyObjectExt, Py, PyAny, PyClassInitializer, PyResult, Python, pyclass, pymethods,
};
use refix_message::{Scope as CoreScope, Tag};
use std::sync::Arc;

/// A field read as text, or as a member of an enum.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Str {
    coded: Option<Arc<Coded>>,
}

#[pymethods]
impl Str {
    #[new]
    #[pyo3(signature = (tag, r#enum = None, /, *, required = false))]
    fn new(
        tag: u32,
        r#enum: Option<Bound<'_, PyType>>,
        required: bool,
    ) -> PyResult<PyClassInitializer<Self>> {
        let coded = r#enum.map(Coded::text).transpose()?.map(Arc::new);
        let value_type = match &coded {
            Some(coded) => ValueType::CodedStr(Arc::clone(coded)),
            None => ValueType::Str,
        };
        let field = Field::new(tag, required, value_type);
        Ok(PyClassInitializer::from(field).add_subclass(Self { coded }))
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let coded = slf.get().coded.as_deref();
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            match (raw::get_str(py, scope, tag)?, coded) {
                (Some(value), Some(coded)) => coded.member(value.into_any()),
                (value, _) => value.into_bound_py_any(py),
            }
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Field::repr(slf.as_super(), slf.get().coded.as_deref())
    }
}

/// A field read as an integer, or as a member of an enum.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Int {
    coded: Option<Arc<Coded>>,
}

#[pymethods]
impl Int {
    #[new]
    #[pyo3(signature = (tag, r#enum = None, /, *, required = false))]
    fn new(
        tag: u32,
        r#enum: Option<Bound<'_, PyType>>,
        required: bool,
    ) -> PyResult<PyClassInitializer<Self>> {
        let coded = r#enum.map(Coded::integer).transpose()?.map(Arc::new);
        let value_type = match &coded {
            Some(coded) => ValueType::CodedInt(Arc::clone(coded)),
            None => ValueType::Int,
        };
        let field = Field::new(tag, required, value_type);
        Ok(PyClassInitializer::from(field).add_subclass(Self { coded }))
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let coded = slf.get().coded.as_deref();
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            match (raw::get_int(scope, tag)?, coded) {
                (Some(value), Some(coded)) => coded.member(value.into_bound_py_any(py)?),
                (value, _) => value.into_bound_py_any(py),
            }
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Field::repr(slf.as_super(), slf.get().coded.as_deref())
    }
}

/// A field read as a non-negative integer.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Uint;

#[pymethods]
impl Uint {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::Uint)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_uint(scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a `Decimal`.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Decimal;

#[pymethods]
impl Decimal {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::Decimal)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_decimal(py, scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a boolean.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Bool;

#[pymethods]
impl Bool {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::Bool)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_bool(scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as bytes.
///
/// `length` is the tag of the field that counts the bytes of a data field.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Bytes {
    length: Option<u32>,
}

#[pymethods]
impl Bytes {
    #[new]
    #[pyo3(signature = (tag, /, *, length = None, required = false))]
    fn new(tag: u32, length: Option<u32>, required: bool) -> PyClassInitializer<Self> {
        let value_type = ValueType::Bytes {
            length: length.map(Tag),
        };
        PyClassInitializer::from(Field::new(tag, required, value_type))
            .add_subclass(Self { length })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let name = slf.get_type().qualname()?;
        let field = slf.as_super().get();
        let length = match slf.get().length {
            Some(length) => format!(", length={length}"),
            None => String::new(),
        };
        let required = field.required_argument();
        Ok(format!("{name}({}{length}{required})", field.tag()))
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get(py, scope, tag).into_bound_py_any(py)
        })
    }
}

/// A field read as a `date`.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Date;

#[pymethods]
impl Date {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::Date)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_date(py, scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a naive `time`.
///
/// Truncates to the microsecond.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct Time;

#[pymethods]
impl Time {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::Time)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_time(py, scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as nanoseconds since midnight.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct TimeNs;

#[pymethods]
impl TimeNs {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::read_only(tag, required)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_time_ns(scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a UTC `datetime`.
///
/// Truncates to the microsecond.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct UtcTimestamp;

#[pymethods]
impl UtcTimestamp {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::UtcTimestamp))
            .add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_utc_timestamp(py, scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as nanoseconds since the Unix epoch.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct UtcTimestampNs;

#[pymethods]
impl UtcTimestampNs {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::read_only(tag, required)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_utc_timestamp_ns(scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a `MonthYear`.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct MonthYear;

#[pymethods]
impl MonthYear {
    #[new]
    #[pyo3(signature = (tag, /, *, required = false))]
    fn new(tag: u32, required: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Field::new(tag, required, ValueType::MonthYear)).add_subclass(Self)
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            raw::get_month_year(py, scope, tag)?.into_bound_py_any(py)
        })
    }
}

/// A field read as a tuple of text values, or of members of an enum.
#[pyclass(extends = Field, frozen, module = "refix.fields")]
pub(crate) struct MultipleValues {
    coded: Option<Arc<Coded>>,
}

#[pymethods]
impl MultipleValues {
    #[new]
    #[pyo3(signature = (tag, r#enum = None, /, *, required = false))]
    fn new(
        tag: u32,
        r#enum: Option<Bound<'_, PyType>>,
        required: bool,
    ) -> PyResult<PyClassInitializer<Self>> {
        let coded = r#enum.map(Coded::text).transpose()?.map(Arc::new);
        let field = Field::new(tag, required, ValueType::MultipleValues(coded.clone()));
        Ok(PyClassInitializer::from(field).add_subclass(Self { coded }))
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let coded = slf.get().coded.as_deref();
        Field::get(slf.as_super(), obj, |py, scope, tag| {
            match (raw::get_multiple_values(py, scope, tag)?, coded) {
                (Some(values), Some(coded)) => {
                    let members: Vec<_> = values
                        .iter()
                        .map(|value| coded.member(value))
                        .collect::<PyResult<_>>()?;
                    PyTuple::new(py, members).map(Bound::into_any)
                }
                (values, _) => values.into_bound_py_any(py),
            }
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Field::repr(slf.as_super(), slf.get().coded.as_deref())
    }
}

/// The type of value that the keyword of a declaration takes.
#[derive(Clone)]
pub(super) enum ValueType {
    Str,
    /// A member of the enum of the declaration, written as text.
    CodedStr(Arc<Coded>),
    Int,
    /// A member of the enum of the declaration, written as an integer.
    CodedInt(Arc<Coded>),
    Uint,
    Decimal,
    Bool,
    /// Bytes, written after the field `length` that counts them when the declaration names it.
    Bytes {
        length: Option<Tag>,
    },
    Date,
    Time,
    UtcTimestamp,
    MonthYear,
    /// A sequence of text values, or of members of the enum when the declaration has one.
    MultipleValues(Option<Arc<Coded>>),
    /// A sequence of objects of this class, the instances of a group.
    Group(Arc<Py<PyType>>),
}

// The base class for every field type.
#[pyclass(subclass, frozen, name = "_Field", module = "refix._core")]
pub(crate) struct Field {
    tag: u32,
    required: bool,
    /// The type of value its keyword takes, or `None` when it has no keyword.
    value_type: Option<ValueType>,
    attribute: Attribute,
}

impl Field {
    pub(super) fn new(tag: u32, required: bool, value_type: ValueType) -> Self {
        Self {
            tag,
            required,
            value_type: Some(value_type),
            attribute: Attribute::new(),
        }
    }

    /// A declaration that only reads its field, and so has no keyword.
    pub(super) fn read_only(tag: u32, required: bool) -> Self {
        Self {
            tag,
            required,
            value_type: None,
            attribute: Attribute::new(),
        }
    }

    pub(super) fn value_type(&self) -> Option<ValueType> {
        self.value_type.clone()
    }

    /// The fields the declaration stands for, in the order they are written.
    ///
    /// Data that names its length stands for two, the length and then the data.
    pub(super) fn tags(&self) -> impl Iterator<Item = Tag> + use<> {
        let length = match self.value_type {
            Some(ValueType::Bytes { length }) => length,
            _ => None,
        };
        length.into_iter().chain([Tag(self.tag)])
    }

    /// Reads the field with `read` and caches the value on the instance.
    fn get<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        read: impl FnOnce(Python<'py>, &CoreScope<'_>, u32) -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Self::get_from(slf, obj, |fields, tag| {
            read(fields.py(), &fields.get().scope(), tag)
        })
    }

    pub(super) fn tag(&self) -> u32 {
        self.tag
    }

    pub(super) fn is_required(&self) -> bool {
        self.required
    }

    /// The keyword as a declaration writes it, or nothing when optional.
    pub(super) fn required_argument(&self) -> &'static str {
        if self.required { ", required=True" } else { "" }
    }

    /// Reads from the object with `read` and caches the value on it. A
    /// required field that reads as `None` is missing.
    pub(super) fn get_from<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        read: impl FnOnce(&Bound<'py, Fields>, u32) -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let field = slf.get();
        field.attribute.get(slf.as_any(), obj, |fields| {
            let value = read(fields, field.tag)?;
            if field.required && value.is_none() {
                return Err(raw::missing(field.tag));
            }
            Ok(value)
        })
    }

    /// Writes the declaration as it is constructed, such as `Str(54, Side)`.
    fn repr(slf: &Bound<'_, Self>, coded: Option<&Coded>) -> PyResult<String> {
        let name = slf.get_type().qualname()?;
        let tag = slf.get().tag;
        let required = slf.get().required_argument();
        match coded {
            Some(coded) => Ok(format!(
                "{name}({tag}, {}{required})",
                coded.name(slf.py())?
            )),
            None => Ok(format!("{name}({tag}{required})")),
        }
    }
}

#[pymethods]
impl Field {
    fn __set_name__(&self, _owner: &Bound<'_, PyAny>, name: Bound<'_, PyString>) {
        self.attribute.set_name(name);
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Self::repr(slf, None)
    }
}
