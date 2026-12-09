use pyo3::exceptions::PyTypeError;
use pyo3::types::{PyAnyMethods, PyTypeMethods};
use pyo3::{Bound, PyAny, PyErr, import_exception};
use refix_message::WriteError as CoreWriteError;

import_exception!(refix.errors, WriteError);

/// Why a value was not written.
pub(crate) enum Refused {
    /// The value is not of a type the field takes.
    WrongType {
        expected: &'static str,
        given: String,
    },
    /// The value is of the right type and has no FIX form.
    Unwritable { shown: String },
    /// Python raised while the value was read.
    Raised(PyErr),
}

impl Refused {
    /// A `value` that is not `expected`, such as "an int".
    pub(crate) fn wrong_type(expected: &'static str, value: &Bound<'_, PyAny>) -> Self {
        let given = value
            .get_type()
            .name()
            .map_or_else(|_| String::from("this value"), |name| name.to_string());
        Self::WrongType { expected, given }
    }

    /// A `value` of the right type that has no FIX form.
    pub(crate) fn unwritable(value: &Bound<'_, PyAny>) -> Self {
        let shown = value
            .repr()
            .map_or_else(|_| String::from("this value"), |repr| repr.to_string());
        Self::Unwritable { shown }
    }

    /// The error that `method` of the writer raises for field `tag`.
    pub(crate) fn by_method(self, method: &str, tag: u32) -> PyErr {
        match self {
            Self::WrongType { expected, given } => {
                PyTypeError::new_err(format!("{method} takes {expected}, not {given}"))
            }
            Self::Unwritable { shown } => {
                let message = format!("{shown} cannot be written to field {tag}");
                WriteError::new_err((tag, message))
            }
            Self::Raised(error) => error,
        }
    }
}

impl From<PyErr> for Refused {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

pub(crate) fn to_py_err(error: CoreWriteError) -> PyErr {
    let (CoreWriteError::EmptyValue { tag }
    | CoreWriteError::SeparatorInValue { tag }
    | CoreWriteError::ReservedTag { tag }
    | CoreWriteError::SessionTag { tag }) = error;
    WriteError::new_err((tag.0, error.to_string()))
}
