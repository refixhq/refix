mod dialect;
mod fields;
mod group;
mod log;
mod raw;
mod stream;
mod tokenizer;
mod values;
mod writer;

use pyo3::prelude::*;

/// Return the package version.
#[pyfunction]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(writer::frame, m)?)?;
    m.add_function(wrap_pyfunction!(writer::frame_raw, m)?)?;
    m.add_class::<dialect::Dialect>()?;
    m.add_class::<raw::RawMessage>()?;
    m.add_class::<raw::Scope>()?;
    m.add_class::<group::GroupTable>()?;
    m.add_class::<group::KnownTags>()?;
    m.add_class::<fields::Message>()?;
    m.add_class::<fields::Component>()?;
    m.add_class::<fields::GroupInstance>()?;
    m.add_class::<fields::Group>()?;
    m.add_class::<fields::View>()?;
    m.add_class::<fields::Str>()?;
    m.add_class::<fields::Int>()?;
    m.add_class::<fields::Uint>()?;
    m.add_class::<fields::Decimal>()?;
    m.add_class::<fields::Bool>()?;
    m.add_class::<fields::Bytes>()?;
    m.add_class::<fields::Date>()?;
    m.add_class::<fields::Time>()?;
    m.add_class::<fields::TimeNs>()?;
    m.add_class::<fields::UtcTimestamp>()?;
    m.add_class::<fields::UtcTimestampNs>()?;
    m.add_class::<fields::MonthYear>()?;
    m.add_class::<fields::MultipleValues>()?;
    m.add_class::<log::LogReader>()?;
    m.add_class::<stream::Garble>()?;
    m.add_class::<stream::MessageStream>()?;
    m.add_class::<tokenizer::Tokenizer>()?;
    m.add_submodule(&values_module(m.py())?)?;
    m.add_class::<writer::FieldWriter>()?;
    m.add_class::<writer::SessionFields>()?;
    m.add("MALFORMED_TAG", refix_message::Tag::MALFORMED.0)?;
    Ok(())
}

/// The module `refix._core.values`, which keeps the values apart from the declarations of
/// `refix.fields` that share their names.
fn values_module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    let name = "refix._core.values";
    let module = PyModule::new(py, name)?;
    module.add_class::<values::Time>()?;
    module.add_class::<values::UtcTimestamp>()?;
    // Python imports a module by its full name only when `sys.modules` has it.
    py.import("sys")?
        .getattr("modules")?
        .set_item(name, &module)?;
    Ok(module)
}
