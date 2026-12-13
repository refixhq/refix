mod attribute;
mod build;
mod coded;
mod declared;
mod field;
mod group;
mod view;

pub(crate) use build::keyword_utc_timestamp;
pub(crate) use field::{
    Bool, Bytes, Date, Decimal, Int, MonthYear, MultipleValues, Str, Time, TimeNs, Uint,
    UtcTimestamp, UtcTimestampNs,
};
pub(crate) use group::Group;
pub(crate) use view::View;

use crate::raw::{RawMessage, Scope};
use declared::DeclaredTags;
use pyo3::exceptions::{PyAttributeError, PyTypeError};
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyAnyMethods, PyDict, PyType, PyTypeMethods};
use pyo3::{Bound, Py, PyAny, PyClassInitializer, PyErr, PyResult, Python, pyclass, pymethods};
use refix_message::{RawMessage as CoreRawMessage, Scope as CoreScope};

/// The base class of a generated message.
#[pyclass(extends = Fields, subclass, frozen, module = "refix.fields")]
pub(crate) struct Message;

#[pymethods]
impl Message {
    #[new]
    #[classmethod]
    #[pyo3(signature = (raw = None, /, **keywords))]
    fn new(
        cls: &Bound<'_, PyType>,
        raw: Option<Bound<'_, RawMessage>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let source = match raw {
            Some(raw) => Source::Message(wrapped(cls, raw, keywords)?.unbind()),
            // A message is sent, so its raw object is always asked for.
            None => {
                let message = RawMessage::new(build::build(cls, keywords)?);
                Source::Message(Py::new(cls.py(), message)?)
            }
        };
        Ok(PyClassInitializer::from(Fields { source }).add_subclass(Self))
    }
}

/// The fields of `message`, which is a generated message.
pub(crate) fn message_fields(message: &Bound<'_, Message>) -> PyResult<Py<RawMessage>> {
    message.as_super().get().message(message.py())
}

/// The base class of a generated component.
#[pyclass(extends = Fields, subclass, frozen, module = "refix.fields")]
pub(crate) struct Component {
    /// The tags of the owner, when the component is a view.
    owner_tags: PyOnceLock<Py<DeclaredTags>>,
}

impl Component {
    /// Makes the component end its groups at the tags of its owner.
    fn set_owner_tags(&self, py: Python<'_>, tags: Py<DeclaredTags>) {
        let _ = self.owner_tags.set(py, tags);
    }
}

#[pymethods]
impl Component {
    #[new]
    #[classmethod]
    #[pyo3(signature = (raw = None, /, **keywords))]
    fn new(
        cls: &Bound<'_, PyType>,
        raw: Option<&Bound<'_, PyAny>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let source = match raw {
            Some(raw) => Source::try_from(wrapped(cls, raw, keywords)?)?,
            None => Source::Built(Built::component(build::build(cls, keywords)?)),
        };
        let component = Self {
            owner_tags: PyOnceLock::new(),
        };
        Ok(PyClassInitializer::from(Fields { source }).add_subclass(component))
    }

    // Shows the fields the class declares.
    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let class = slf.get_type();
        let name = class.qualname()?;
        let tags = DeclaredTags::of(&class)?;
        let scope = slf.as_super().get().scope();
        let fields = scope.display_known(&tags.get().known());
        Ok(format!("{name}({fields})"))
    }
}

/// The base class of a generated group instance.
#[pyclass(extends = Fields, subclass, frozen, module = "refix.fields")]
pub(crate) struct GroupInstance;

#[pymethods]
impl GroupInstance {
    #[new]
    #[classmethod]
    #[pyo3(signature = (raw = None, /, **keywords))]
    fn new(
        cls: &Bound<'_, PyType>,
        raw: Option<Bound<'_, Scope>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let source = match raw {
            Some(raw) => Source::Scope(wrapped(cls, raw, keywords)?.unbind()),
            None => Source::Built(Built::group_instance(build::build(cls, keywords)?)),
        };
        Ok(PyClassInitializer::from(Fields { source }).add_subclass(Self))
    }
}

// The base class for messages, components and groups, which all expose fields.
#[pyclass(subclass, frozen, name = "_Fields", module = "refix._core")]
pub(crate) struct Fields {
    source: Source,
}

impl Fields {
    fn scope(&self) -> CoreScope<'_> {
        match &self.source {
            Source::Message(message) => message.get().scope(),
            Source::Scope(scope) => scope.get().scope(),
            Source::Built(built) => built.message.scope(),
        }
    }

    /// Whether the fields are those of a component or a group instance built from keywords.
    ///
    /// A built component holds only its own fields, whereas a component
    /// that's a view on an existing message holds every field of its owner.
    /// This enables an optimisation for copying a built component,
    /// where we just copy it in one piece rather than walking its fields
    /// to keep those its class declares.
    fn is_built(&self) -> bool {
        matches!(self.source, Source::Built(_))
    }

    /// The message the fields are part of.
    fn message(&self, py: Python<'_>) -> PyResult<Py<RawMessage>> {
        match &self.source {
            Source::Message(message) => Ok(message.clone_ref(py)),
            Source::Scope(scope) => Ok(scope.get().message(py)),
            Source::Built(built) => built.raw_message(py),
        }
    }

    /// Returns the tags that end a group read from these fields. A view
    /// reads the fields of its owner, so it uses the owner's.
    fn known_tags<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, DeclaredTags>> {
        let py = slf.py();
        if let Ok(component) = slf.cast::<Component>()
            && let Some(tags) = component.get().owner_tags.get(py)
        {
            return Ok(tags.bind(py).clone());
        }
        DeclaredTags::of(&slf.get_type())
    }
}

#[pymethods]
impl Fields {
    /// The message or scope the fields are read from.
    #[getter]
    fn raw(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match &self.source {
            Source::Message(message) => Ok(message.clone_ref(py).into_any()),
            Source::Scope(scope) => Ok(scope.clone_ref(py).into_any()),
            Source::Built(built) => built.raw(py),
        }
    }

    /// Wrap a received message or a part of one.
    #[classmethod]
    #[pyo3(signature = (raw, /))]
    fn from_raw<'py>(
        cls: &Bound<'py, PyType>,
        raw: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        cls.call1((raw,))
    }

    fn __setattr__(slf: &Bound<'_, Self>, name: &str, _value: &Bound<'_, PyAny>) -> PyResult<()> {
        immutable(slf, name)
    }

    fn __delattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<()> {
        immutable(slf, name)
    }

    // Fields is immutable so the copy is just self.
    fn __copy__(slf: Bound<'_, Self>) -> Bound<'_, Self> {
        slf
    }

    fn __deepcopy__<'py>(slf: Bound<'py, Self>, _memo: &Bound<'py, PyAny>) -> Bound<'py, Self> {
        slf
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let name = slf.get_type().qualname()?;
        let raw = slf.get().raw(slf.py())?;
        Ok(format!("{name}({})", raw.bind(slf.py()).str()?))
    }
}

/// Returns `raw` for an object of `class` to wrap, which takes no keywords.
fn wrapped<T>(
    class: &Bound<'_, PyType>,
    raw: T,
    keywords: Option<&Bound<'_, PyDict>>,
) -> PyResult<T> {
    match keywords {
        Some(_) => Err(build::raw_and_keywords(class)?),
        None => Ok(raw),
    }
}

fn immutable(object: &Bound<'_, Fields>, name: &str) -> PyResult<()> {
    let class = object.get_type().qualname()?;
    Err(PyAttributeError::new_err(format!(
        "cannot change '{name}': '{class}' objects are immutable"
    )))
}

enum Source {
    Message(Py<RawMessage>),
    Scope(Py<Scope>),
    Built(Built),
}

/// The fields of a component or a group instance built from keywords.
///
/// A built part is mostly copied into its owner and never asked for its raw object.
/// So it keeps its fields here, and makes the Python objects the first time they are asked for.
struct Built {
    /// The fields, read without a Python object.
    message: CoreRawMessage,
    /// The message as a Python object, which holds a copy of the fields.
    raw_message: PyOnceLock<Py<RawMessage>>,
    /// The scope of the whole message, for a group instance, whose raw object is a scope.
    raw_scope: Option<PyOnceLock<Py<Scope>>>,
}

impl Built {
    /// The fields of a built component, whose raw object is the message.
    fn component(message: CoreRawMessage) -> Self {
        Self {
            message,
            raw_message: PyOnceLock::new(),
            raw_scope: None,
        }
    }

    /// The fields of a built group instance, whose raw object is a scope.
    fn group_instance(message: CoreRawMessage) -> Self {
        Self {
            raw_scope: Some(PyOnceLock::new()),
            ..Self::component(message)
        }
    }

    /// The message as a Python object, made on first use.
    fn raw_message(&self, py: Python<'_>) -> PyResult<Py<RawMessage>> {
        let message = self
            .raw_message
            .get_or_try_init(py, || Py::new(py, RawMessage::new(self.message.clone())))?;
        Ok(message.clone_ref(py))
    }

    /// The object that `raw` gives.
    fn raw(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let Some(raw_scope) = &self.raw_scope else {
            return Ok(self.raw_message(py)?.into_any());
        };
        let scope =
            raw_scope.get_or_try_init(py, || Py::new(py, Scope::whole(self.raw_message(py)?)))?;
        Ok(scope.clone_ref(py).into_any())
    }
}

impl TryFrom<&Bound<'_, PyAny>> for Source {
    type Error = PyErr;

    fn try_from(raw: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(message) = raw.cast::<RawMessage>() {
            Ok(Self::Message(message.clone().unbind()))
        } else if let Ok(scope) = raw.cast::<Scope>() {
            Ok(Self::Scope(scope.clone().unbind()))
        } else {
            let name = raw.get_type().qualname()?;
            Err(PyTypeError::new_err(format!(
                "'{name}' object is not a RawMessage or a Scope"
            )))
        }
    }
}
