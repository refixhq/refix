use super::Fields;
use super::coded::Coded;
use super::declared::DeclaredTags;
use super::field::{Field, ValueType};
use super::view::View;
use crate::values;
use crate::writer::{Refused, value};
use pyo3::exceptions::PyTypeError;
use pyo3::types::{
    PyAnyMethods, PyBool, PyBoolMethods, PyBytes, PyBytesMethods, PyDateTime, PyDict,
    PyDictMethods, PyInt, PyList, PyString, PyStringMethods, PyTime, PyTuple, PyTupleMethods,
    PyType, PyTypeMethods,
};
use pyo3::{Bound, Py, PyAny, PyErr, PyResult, intern, pyclass};
use refix_message::{FieldWriter, RawMessage as CoreRawMessage, Tag, UtcTimestamp};

/// The digits in the fraction of a time or a timestamp given as a keyword.
const MILLISECONDS: u8 = 3;

// The keywords a class takes, in the order their fields are written.
//
// Built on first use and kept on the class.
#[pyclass(frozen, name = "_DeclaredKeywords", module = "refix._core")]
struct DeclaredKeywords {
    /// The address of the class the keywords were built for.
    /// A subclass finds its parent's keywords first and needs its own.
    class: usize,
    keywords: Vec<Keyword>,
    /// How many of the keywords are required.
    required: usize,
    /// The place of each keyword in `keywords`.
    places: Py<PyDict>,
}

/// One keyword and what is declared under its name.
struct Keyword {
    name: Py<PyString>,
    declaration: Declaration,
}

/// What a class declares under the name of a keyword.
enum Declaration {
    Field {
        tag: Tag,
        required: bool,
        value_type: ValueType,
    },
    /// A component of this class.
    Component(Py<PyType>),
}

impl DeclaredKeywords {
    /// Returns the keywords of `class`, building them on first use.
    fn of<'py>(class: &Bound<'py, PyType>) -> PyResult<Bound<'py, Self>> {
        let py = class.py();
        let name = intern!(py, "_refix_keywords");
        if let Some(found) = class.getattr_opt(name)?
            && let Ok(keywords) = found.cast_into::<Self>()
            && keywords.get().class == class.as_ptr() as usize
        {
            return Ok(keywords);
        }

        let keywords = Bound::new(py, Self::build(class)?)?;
        class.setattr(name, &keywords)?;
        Ok(keywords)
    }

    fn build(class: &Bound<'_, PyType>) -> PyResult<Self> {
        let py = class.py();
        let mut keywords = Vec::new();

        // Base classes come first, so their fields keep their place.
        for base in class.mro().iter().rev() {
            let namespace = base.getattr(intern!(py, "__dict__"))?;
            for item in namespace.call_method0(intern!(py, "items"))?.try_iter()? {
                let (name, declared): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
                let Ok(name) = name.cast_into::<PyString>() else {
                    continue;
                };
                if let Some(declaration) = declaration_of(&name, &declared)? {
                    let name = name.unbind();
                    keywords.push(Keyword { name, declaration });
                }
            }
        }

        // A field that is written elsewhere has no keyword.
        let lengths: Vec<Tag> = keywords.iter().filter_map(Keyword::length).collect();
        let is_written_elsewhere =
            |tag: Tag| lengths.contains(&tag) || tag.is_framing() || tag.is_session();
        keywords.retain(|keyword| !keyword.tag().is_some_and(is_written_elsewhere));

        let places = PyDict::new(py);
        for (place, keyword) in keywords.iter().enumerate() {
            places.set_item(keyword.name.bind(py), place)?;
        }
        let required = keywords
            .iter()
            .filter(|keyword| keyword.is_required())
            .count();
        Ok(Self {
            class: class.as_ptr() as usize,
            keywords,
            required,
            places: places.unbind(),
        })
    }

    /// The error for a call that gave only `given` and left required keywords out, worded as
    /// Python words it.
    fn missing(
        &self,
        class: &Bound<'_, PyType>,
        given: &[(usize, Bound<'_, PyAny>)],
    ) -> PyResult<PyErr> {
        let py = class.py();
        let mut names = Vec::new();
        for (place, keyword) in self.keywords.iter().enumerate() {
            if keyword.is_required() && !given.iter().any(|(given, _)| *given == place) {
                names.push(format!("'{}'", keyword.name.bind(py).to_str()?));
            }
        }
        let arguments = if names.len() == 1 {
            "argument"
        } else {
            "arguments"
        };
        let listed = match names.as_slice() {
            [rest @ .., last] if rest.len() > 1 => format!("{}, and {last}", rest.join(", ")),
            names => names.join(" and "),
        };
        Ok(PyTypeError::new_err(format!(
            "{}() missing {} required keyword-only {arguments}: {listed}",
            class.qualname()?,
            names.len()
        )))
    }

    /// Returns the place of the keyword `name` among the declared ones.
    fn place(&self, class: &Bound<'_, PyType>, name: &Bound<'_, PyAny>) -> PyResult<usize> {
        match self.places.bind(class.py()).get_item(name)? {
            Some(place) => place.extract(),
            None => Err(PyTypeError::new_err(format!(
                "{}() got an unexpected keyword argument '{name}'",
                class.qualname()?
            ))),
        }
    }
}

/// Returns what `declared`, assigned to `name` in a class, gives the class as a keyword, or `None`
/// when it gives none.
fn declaration_of(
    name: &Bound<'_, PyString>,
    declared: &Bound<'_, PyAny>,
) -> PyResult<Option<Declaration>> {
    if let Ok(field) = declared.cast::<Field>() {
        let field = field.get();
        // A declaration that only reads its field has no value type, so we just return None.
        let Some(value_type) = field.value_type() else {
            return Ok(None);
        };
        return Ok(Some(Declaration::Field {
            tag: Tag(field.tag()),
            required: field.is_required(),
            value_type,
        }));
    }
    let Ok(view) = declared.cast::<View>() else {
        return Ok(None);
    };
    // The trailer of a message is not built with it.
    if name.to_str()? == "trailer" {
        return Ok(None);
    }
    let component = view.get().component().clone_ref(declared.py());
    Ok(Some(Declaration::Component(component)))
}

/// Writes the fields that `keywords` give an object of `class`.
pub(super) fn build(
    class: &Bound<'_, PyType>,
    keywords: Option<&Bound<'_, PyDict>>,
) -> PyResult<CoreRawMessage> {
    let declared = DeclaredKeywords::of(class)?;
    let declared = declared.get();
    let mut given = Vec::with_capacity(keywords.map_or(0, PyDictMethods::len));
    let mut required = 0;
    for (name, value) in keywords.into_iter().flatten() {
        let place = declared.place(class, &name)?;
        if declared.keywords[place].is_required() {
            required += 1;
        } else if value.is_none() {
            // A keyword that is `None` leaves its field out, which a required one cannot do.
            continue;
        }
        given.push((place, value));
    }
    if required < declared.required {
        return Err(declared.missing(class, &given)?);
    }

    // The fields are written in the order of the class, not of the call.
    given.sort_unstable_by_key(|(place, _)| *place);
    let mut writer = FieldWriter::new();
    for (place, value) in &given {
        declared.keywords[*place].write(&mut writer, value)?;
    }
    Ok(writer.finish())
}

/// The error for keywords given with a raw object to wrap.
pub(super) fn raw_and_keywords(class: &Bound<'_, PyType>) -> PyResult<PyErr> {
    Ok(PyTypeError::new_err(format!(
        "{}() takes a raw object or keywords, not both",
        class.qualname()?
    )))
}

impl Keyword {
    /// Whether the class declares this keyword as required.
    fn is_required(&self) -> bool {
        matches!(self.declaration, Declaration::Field { required: true, .. })
    }

    /// The field this keyword writes, when it writes one.
    fn tag(&self) -> Option<Tag> {
        match &self.declaration {
            Declaration::Field { tag, .. } => Some(*tag),
            Declaration::Component(_) => None,
        }
    }

    /// The field that counts the bytes of the data this keyword writes, when it writes data.
    fn length(&self) -> Option<Tag> {
        match &self.declaration {
            Declaration::Field {
                value_type: ValueType::Bytes { length },
                ..
            } => *length,
            _ => None,
        }
    }

    /// Writes `value` as what this keyword declares.
    fn write(&self, writer: &mut FieldWriter, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let name = self.name.bind(value.py());
        let (tag, written) = match &self.declaration {
            Declaration::Field {
                tag, value_type, ..
            } => {
                let tag = *tag;
                let written = match value_type {
                    ValueType::Str => text(writer, tag, value),
                    ValueType::CodedStr(coded) => coded_text(writer, tag, coded, value),
                    ValueType::Int => int(writer, tag, value),
                    ValueType::CodedInt(coded) => coded_int(writer, tag, coded, value),
                    ValueType::Uint => uint(writer, tag, value),
                    ValueType::Decimal => value::write_decimal(writer, tag, value),
                    ValueType::Bool => boolean(writer, tag, value),
                    ValueType::Bytes { length } => bytes(writer, tag, *length, value),
                    ValueType::Date => date(writer, tag, value),
                    ValueType::Time => time(writer, tag, value),
                    ValueType::UtcTimestamp => keyword_utc_timestamp(value)
                        .map(|stamp| writer.write_utc_timestamp(tag, stamp)),
                    ValueType::MonthYear => month_year(writer, tag, value),
                    ValueType::MultipleValues(coded) => {
                        multiple_values(writer, tag, coded.as_deref(), value)
                    }
                    ValueType::Group(instance) => group(writer, tag, instance, value),
                };
                (Some(tag.0), written)
            }
            Declaration::Component(component) => (None, copy_component(writer, component, value)),
        };
        written.map_err(|refused| match name.to_str() {
            Ok(name) => refused.by_keyword(name, tag),
            Err(error) => error,
        })
    }
}

fn text(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    let Ok(text) = value.cast::<PyString>() else {
        return Err(Refused::wrong_type("a str", value));
    };
    Ok(writer.write_str(tag, text.to_str()?)?)
}

fn coded_text(
    writer: &mut FieldWriter,
    tag: Tag,
    coded: &Coded,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    let Some(code) = coded.code(value)? else {
        return Err(Refused::wrong_type(coded.expected(value.py())?, value));
    };
    // An `Unrecognized` can hold a value of any type.
    let Ok(code) = code.cast::<PyString>() else {
        return Err(Refused::unwritable(value));
    };
    Ok(writer.write_str(tag, code.to_str()?)?)
}

fn int(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    let number = whole(value)?.extract();
    writer.write_int(tag, number.map_err(|_| Refused::unwritable(value))?);
    Ok(())
}

fn coded_int(
    writer: &mut FieldWriter,
    tag: Tag,
    coded: &Coded,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    let Some(code) = coded.code(value)? else {
        return Err(Refused::wrong_type(coded.expected(value.py())?, value));
    };
    // An `Unrecognized` can hold a value of any type.
    let number = whole(&code).ok().and_then(|code| code.extract().ok());
    writer.write_int(tag, number.ok_or_else(|| Refused::unwritable(value))?);
    Ok(())
}

fn uint(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    let number = whole(value)?.extract();
    writer.write_uint(tag, number.map_err(|_| Refused::unwritable(value))?);
    Ok(())
}

/// Returns `value` when it is an `int` and not a `bool`.
fn whole<'a, 'py>(value: &'a Bound<'py, PyAny>) -> Result<&'a Bound<'py, PyAny>, Refused> {
    if !value.is_instance_of::<PyInt>() || value.is_instance_of::<PyBool>() {
        return Err(Refused::wrong_type("an int", value));
    }
    Ok(value)
}

fn boolean(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    let Ok(flag) = value.cast::<PyBool>() else {
        return Err(Refused::wrong_type("a bool", value));
    };
    writer.write_bool(tag, flag.is_true());
    Ok(())
}

fn bytes(
    writer: &mut FieldWriter,
    tag: Tag,
    length: Option<Tag>,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    let Ok(bytes) = value.cast::<PyBytes>() else {
        return Err(Refused::wrong_type("bytes", value));
    };
    match length {
        Some(length) => writer.write_data(length, tag, bytes.as_bytes())?,
        None => writer.write(tag, bytes.as_bytes())?,
    }
    Ok(())
}

fn date(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    writer.write_date(tag, value::date(value)?);
    Ok(())
}

fn time(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    let time = if let Ok(time) = value.cast::<values::Time>() {
        time.get().core()
    } else if value.is_instance_of::<PyTime>() {
        value::time(value, MILLISECONDS)?
    } else {
        return Err(Refused::wrong_type("a time or a values.Time", value));
    };
    writer.write_time(tag, time);
    Ok(())
}

/// The timestamp that `value` gives as a keyword.
///
/// Takes a `values.UtcTimestamp`, or a `datetime`, which is cut to the millisecond.
pub(crate) fn keyword_utc_timestamp(value: &Bound<'_, PyAny>) -> Result<UtcTimestamp, Refused> {
    if let Ok(stamp) = value.cast::<values::UtcTimestamp>() {
        Ok(stamp.get().core())
    } else if value.is_instance_of::<PyDateTime>() {
        value::utc_timestamp(value, MILLISECONDS)
    } else {
        Err(Refused::wrong_type(
            "a datetime or a values.UtcTimestamp",
            value,
        ))
    }
}

fn month_year(writer: &mut FieldWriter, tag: Tag, value: &Bound<'_, PyAny>) -> Result<(), Refused> {
    writer.write_month_year(tag, value::month_year(value)?);
    Ok(())
}

fn multiple_values(
    writer: &mut FieldWriter,
    tag: Tag,
    coded: Option<&Coded>,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    // A `str` is a sequence too, and would be written one character at a time.
    if !value.is_instance_of::<PyTuple>() && !value.is_instance_of::<PyList>() {
        return Err(Refused::wrong_type("a tuple or a list", value));
    }
    let mut joined = String::new();
    for item in value.try_iter()? {
        let item = item?;
        let code = one_of_multiple_values(coded, &item)?;
        let code = code.to_str()?;
        // A space parts two values, so a value cannot hold one.
        if code.is_empty() || code.contains(' ') {
            return Err(Refused::unwritable(&item));
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(code);
    }
    Ok(writer.write_str(tag, &joined)?)
}

/// Returns the text that `item`, one of the values of a field, is written as.
fn one_of_multiple_values<'py>(
    coded: Option<&Coded>,
    item: &Bound<'py, PyAny>,
) -> Result<Bound<'py, PyString>, Refused> {
    let Some(coded) = coded else {
        return match item.cast::<PyString>() {
            Ok(text) => Ok(text.clone()),
            Err(_) => Err(Refused::wrong_type("str values", item)),
        };
    };
    let Some(code) = coded.code(item)? else {
        let expected = format!("members of {} or Unrecognized", coded.name(item.py())?);
        return Err(Refused::wrong_type(expected, item));
    };
    // An `Unrecognized` can hold a value of any type.
    code.cast_into::<PyString>()
        .map_err(|_| Refused::unwritable(item))
}

/// Copies the fields of `value`, an object of the class `component`.
fn copy_component(
    writer: &mut FieldWriter,
    component: &Py<PyType>,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    let fields = object_of(component.bind(value.py()), value, "an object of")?;
    let scope = fields.get().scope();
    // A built component holds its own fields alone, so they are copied in one piece.
    if fields.get().is_built() {
        return Ok(writer.copy_fields(scope)?);
    }
    // A component read from a message sees every field of its owner, so only the fields its
    // class declares are copied. A field that framing or a session writes is left out.
    let declared = DeclaredTags::of(&value.get_type())?;
    for field in scope.fields() {
        let tag = field.tag();
        if declared.get().contains(tag) && !tag.is_framing() && !tag.is_session() {
            writer.copy_field(field)?;
        }
    }
    Ok(())
}

/// Writes the count of `value`, a sequence of objects of the class `instance`, then their fields.
fn group(
    writer: &mut FieldWriter,
    tag: Tag,
    instance: &Py<PyType>,
    value: &Bound<'_, PyAny>,
) -> Result<(), Refused> {
    if !value.is_instance_of::<PyTuple>() && !value.is_instance_of::<PyList>() {
        return Err(Refused::wrong_type("a tuple or a list", value));
    }
    let count = value.len()?;
    // A group with no instances is left out, which is how a message without it reads.
    if count == 0 {
        return Ok(());
    }
    let class = instance.bind(value.py());
    let Some(first) = DeclaredTags::of(class)?.get().first() else {
        let name = class.qualname()?;
        return Err(PyTypeError::new_err(format!("'{name}' declares no fields")).into());
    };
    writer.write_uint(tag, u64::try_from(count).expect("a length fits in 64 bits"));
    for item in value.try_iter()? {
        let item = item?;
        let scope = object_of(class, &item, "objects of")?.get().scope();
        // The first field of an instance is what parts it from the one before.
        if scope.fields().next().map(|field| field.tag()) != Some(first) {
            let shown = format!("an instance that does not start with field {}", first.0);
            return Err(Refused::Unwritable { shown });
        }
        writer.copy_fields(scope)?;
    }
    Ok(())
}

/// Returns `value` when it is an object of `class`, and refuses it as not `expected` otherwise.
fn object_of<'a, 'py>(
    class: &Bound<'py, PyType>,
    value: &'a Bound<'py, PyAny>,
    expected: &str,
) -> Result<&'a Bound<'py, Fields>, Refused> {
    if value.is_instance(class)?
        && let Ok(fields) = value.cast::<Fields>()
    {
        return Ok(fields);
    }
    let expected = format!("{expected} {}", class.qualname()?);
    Err(Refused::wrong_type(expected, value))
}
