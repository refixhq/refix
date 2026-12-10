use super::field::{Field, Str, TimeNs, UtcTimestampNs};
use super::view::View;
use crate::raw::RawMessage;
use crate::writer::Refused;
use pyo3::exceptions::PyTypeError;
use pyo3::types::{
    PyAnyMethods, PyDict, PyDictMethods, PyString, PyStringMethods, PyTupleMethods, PyType,
    PyTypeMethods,
};
use pyo3::{Bound, Py, PyAny, PyErr, PyResult, intern, pyclass};
use refix_message::{FieldWriter, Tag};

// The keywords a class takes, in the order their fields are written.
//
// Built on first use and kept on the class.
#[pyclass(frozen, name = "_DeclaredKeywords", module = "refix._core")]
struct DeclaredKeywords {
    // The address of the class the keywords were built for.
    // A subclass finds its parent's keywords first and needs its own.
    class: usize,
    keywords: Vec<Keyword>,
    // The place of each keyword in `keywords`.
    places: Py<PyDict>,
}

// One keyword and what it writes.
struct Keyword {
    name: Py<PyString>,
    value_type: ValueType,
}

// The type of value a keyword takes, with the field it writes.
enum ValueType {
    Str(Tag),
    // A type of value that is not written yet.
    Unsupported,
}

impl DeclaredKeywords {
    // Returns the keywords of `class`, building them on first use.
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
                let (name, value): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
                let Ok(name) = name.cast_into::<PyString>() else {
                    continue;
                };
                if let Some(value_type) = value_type_of(&name, &value)? {
                    let name = name.unbind();
                    keywords.push(Keyword { name, value_type });
                }
            }
        }

        let places = PyDict::new(py);
        for (place, keyword) in keywords.iter().enumerate() {
            places.set_item(keyword.name.bind(py), place)?;
        }
        Ok(Self {
            class: class.as_ptr() as usize,
            keywords,
            places: places.unbind(),
        })
    }

    // Returns the place of the keyword `name` among the declared ones.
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

// Returns the type of value that the declaration `value`, assigned to `name`, takes, or `None`
// when it is not a keyword of its class.
fn value_type_of(
    name: &Bound<'_, PyString>,
    value: &Bound<'_, PyAny>,
) -> PyResult<Option<ValueType>> {
    if value.cast::<View>().is_ok() {
        // The header and the trailer of a message are not built with it.
        let name = name.to_str()?;
        return Ok((name != "header" && name != "trailer").then_some(ValueType::Unsupported));
    }
    let Ok(field) = value.cast::<Field>() else {
        return Ok(None);
    };
    // A time has one keyword, and its nanosecond declaration reads the same field.
    if value.cast::<TimeNs>().is_ok() || value.cast::<UtcTimestampNs>().is_ok() {
        return Ok(None);
    }
    let tag = Tag(field.get().tag());
    let value_type = match value.cast::<Str>() {
        Ok(text) if !text.get().is_coded() => ValueType::Str(tag),
        _ => ValueType::Unsupported,
    };
    Ok(Some(value_type))
}

// Writes the fields that `keywords` give an object of `class`.
pub(super) fn build(
    class: &Bound<'_, PyType>,
    keywords: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<RawMessage>> {
    let py = class.py();
    let mut writer = FieldWriter::new();
    if let Some(keywords) = keywords {
        let declared = DeclaredKeywords::of(class)?;
        let declared = declared.get();
        let mut given = Vec::with_capacity(keywords.len());
        for (name, value) in keywords.iter() {
            let place = declared.place(class, &name)?;
            // A keyword that is `None` leaves its field out.
            if !value.is_none() {
                given.push((place, value));
            }
        }

        // The fields are written in the order of the class, not of the call.
        given.sort_unstable_by_key(|(place, _)| *place);
        for (place, value) in &given {
            declared.keywords[*place].write(class, &mut writer, value)?;
        }
    }
    Py::new(py, RawMessage::new(writer.finish()))
}

// The error for keywords given with a raw object to wrap.
pub(super) fn raw_and_keywords(class: &Bound<'_, PyType>) -> PyResult<PyErr> {
    Ok(PyTypeError::new_err(format!(
        "{}() takes a raw object or keywords, not both",
        class.qualname()?
    )))
}

impl Keyword {
    // Writes `value` as the field of this keyword.
    fn write(
        &self,
        class: &Bound<'_, PyType>,
        writer: &mut FieldWriter,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let name = self.name.bind(class.py());
        let (tag, written) = match self.value_type {
            ValueType::Str(tag) => (tag, text(writer, tag, value)),
            ValueType::Unsupported => {
                return Err(PyTypeError::new_err(format!(
                    "{}() cannot take '{name}' yet",
                    class.qualname()?
                )));
            }
        };
        written.map_err(|refused| match name.to_str() {
            Ok(name) => refused.by_keyword(name, tag.0),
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
