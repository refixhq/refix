use super::field::{Field, TimeNs, UtcTimestampNs};
use super::view::View;
use crate::raw::RawMessage;
use pyo3::exceptions::PyTypeError;
use pyo3::types::{
    PyAnyMethods, PyDict, PyDictMethods, PyString, PyStringMethods, PyTupleMethods, PyType,
    PyTypeMethods,
};
use pyo3::{Bound, Py, PyAny, PyErr, PyResult, intern, pyclass};
use refix_message::FieldWriter;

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
                if is_keyword(&name, &value)? {
                    keywords.push(Keyword {
                        name: name.unbind(),
                    });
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

// Whether the declaration `value`, assigned to `name`, is a keyword of its class.
fn is_keyword(name: &Bound<'_, PyString>, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    if value.cast::<View>().is_ok() {
        // The header and the trailer of a message are not built with it.
        let name = name.to_str()?;
        return Ok(name != "header" && name != "trailer");
    }
    // A time has one keyword, and its nanosecond declaration reads the same field.
    let nanoseconds = value.cast::<TimeNs>().is_ok() || value.cast::<UtcTimestampNs>().is_ok();
    Ok(value.cast::<Field>().is_ok() && !nanoseconds)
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
    fn write(
        &self,
        class: &Bound<'_, PyType>,
        _writer: &mut FieldWriter,
        _value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let name = self.name.bind(class.py());
        Err(PyTypeError::new_err(format!(
            "{}() cannot take '{name}' yet",
            class.qualname()?
        )))
    }
}
