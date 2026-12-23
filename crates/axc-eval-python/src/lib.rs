use ::axc_eval as core;
use core::{Column, Dialect};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

fn value_error(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
fn to_value(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    let json = value.py().import("json")?;
    let text: String = json.call_method1("dumps", (value,))?.extract()?;
    serde_json::from_str(&text).map_err(value_error)
}

fn from_value(py: Python<'_>, value: &impl serde::Serialize) -> PyResult<Py<PyAny>> {
    let text = serde_json::to_string(value).map_err(value_error)?;
    Ok(py.import("json")?.call_method1("loads", (text,))?.unbind())
}

fn core_error(error: core::AxcError) -> PyErr {
    let detail = serde_json::to_string(&error).expect("serializing AxcError cannot fail");
    PyValueError::new_err(detail)
}

fn evaluate_with_callback<T>(
    py: Python<'_>,
    evidence_callback: Option<&Bound<'_, PyAny>>,
    evaluate: impl FnOnce(Option<&mut dyn FnMut(&core::EvaluationEvidence)>) -> Result<T, core::AxcError>,
) -> PyResult<T> {
    let mut callback_error = None;
    let mut sink = |evidence: &core::EvaluationEvidence| {
        if let Some(callback) = evidence_callback
            && callback_error.is_none()
            && let Err(error) = from_value(py, evidence).and_then(|value| {
                callback.call1((value,))?;
                Ok(())
            })
        {
            callback_error = Some(error);
        }
    };
    let sink = evidence_callback
        .is_some()
        .then_some(&mut sink as &mut dyn FnMut(&core::EvaluationEvidence));
    let result = evaluate(sink);
    if let Some(error) = callback_error {
        return Err(error);
    }
    result.map_err(core_error)
}

#[pyfunction]
fn validate_catalog(py: Python<'_>, catalog: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let catalog = to_value(catalog)?;
    let parsed = core::validate_catalog(&catalog).map_err(value_error)?;
    from_value(py, &parsed)
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, allow_empty=false))]
fn validate_condition(
    py: Python<'_>,
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    allow_empty: bool,
) -> PyResult<Py<PyAny>> {
    let issues =
        core::validate_condition(&to_value(condition)?, &to_value(catalog)?, allow_empty).map_err(core_error)?;
    from_value(py, &issues)
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, allow_empty=false))]
fn condition_fields(
    py: Python<'_>,
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    allow_empty: bool,
) -> PyResult<Py<PyAny>> {
    let fields = core::condition_fields(&to_value(condition)?, &to_value(catalog)?, allow_empty).map_err(core_error)?;
    from_value(py, &fields)
}
#[pyfunction(name = "matches")]
#[pyo3(signature = (condition, catalog, record, allow_empty=false, evidence_callback=None))]
fn condition_matches(
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
    allow_empty: bool,
    evidence_callback: Option<&Bound<'_, PyAny>>,
) -> PyResult<bool> {
    let py = condition.py();
    let condition_value = to_value(condition)?;
    let catalog_value = to_value(catalog)?;
    let record_value = to_value(record)?;
    let record = record_value
        .as_object()
        .ok_or_else(|| PyValueError::new_err("record must be an object"))?;
    evaluate_with_callback(py, evidence_callback, |sink| {
        core::matches(&condition_value, &catalog_value, record, allow_empty, sink)
    })
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, record, allow_empty=false, evidence_callback=None))]
fn simulate_condition(
    py: Python<'_>,
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
    allow_empty: bool,
    evidence_callback: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let condition_value = to_value(condition)?;
    let catalog_value = to_value(catalog)?;
    let record_value = to_value(record)?;
    let record = record_value
        .as_object()
        .ok_or_else(|| PyValueError::new_err("record must be an object"))?;
    let result = evaluate_with_callback(py, evidence_callback, |sink| {
        core::simulate_condition(&condition_value, &catalog_value, record, allow_empty, sink)
    })?;
    from_value(py, &result)
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, dialect, columns, allow_empty=false))]
fn compile_sql(
    py: Python<'_>,
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    dialect: &str,
    columns: &Bound<'_, PyAny>,
    allow_empty: bool,
) -> PyResult<Py<PyAny>> {
    let dialect = match dialect {
        "clickhouse" => Dialect::Clickhouse,
        "duckdb" => Dialect::Duckdb,
        _ => return Err(PyValueError::new_err("dialect must be clickhouse or duckdb")),
    };
    let columns: BTreeMap<String, Column> = serde_json::from_value(to_value(columns)?).map_err(value_error)?;
    let output = core::compile_sql(
        &to_value(condition)?,
        &to_value(catalog)?,
        dialect,
        &columns,
        allow_empty,
    )
    .map_err(core_error)?;
    from_value(py, &output)
}

#[pyfunction]
fn operators_for(py: Python<'_>, field: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let field = serde_json::from_value(to_value(field)?).map_err(value_error)?;
    from_value(py, &core::operators_for(&field))
}

#[pyfunction]
fn validate_plugin(plan: &Bound<'_, PyAny>, catalog: &Bound<'_, PyAny>) -> PyResult<()> {
    core::validate_plugin(&to_value(plan)?, &to_value(catalog)?).map_err(core_error)
}
#[pyfunction]
fn plugin_fields(py: Python<'_>, plan: &Bound<'_, PyAny>, catalog: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    from_value(
        py,
        &core::plugin_fields(&to_value(plan)?, &to_value(catalog)?).map_err(core_error)?,
    )
}
#[pyfunction]
fn project_plugin_outputs(plugin: &str, outputs: &Bound<'_, PyAny>, result: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    from_value(
        outputs.py(),
        &core::project_plugin_outputs(plugin, &to_value(outputs)?, &to_value(result)?).map_err(core_error)?,
    )
}
#[pyfunction]
#[pyo3(signature=(plan,catalog,record,reply=None,evidence_callback=None))]
fn evaluate_plugin(
    plan: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
    reply: Option<&Bound<'_, PyAny>>,
    evidence_callback: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let py = plan.py();
    let (plan, catalog, record) = (to_value(plan)?, to_value(catalog)?, to_value(record)?);
    let reply = reply.map(to_value).transpose()?;
    from_value(
        py,
        &evaluate_with_callback(py, evidence_callback, |sink| {
            core::evaluate_plugin(&plan, &catalog, &record, reply.as_ref(), sink)
        })?,
    )
}

#[pyfunction]
fn plugin_input(
    bindings: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    from_value(
        record.py(),
        &core::plugin_input(&to_value(bindings)?, &to_value(catalog)?, &to_value(record)?).map_err(core_error)?,
    )
}

#[pymodule]
fn axc_eval(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(report_condition, module)?)?;
    module.add_function(wrap_pyfunction!(skip_condition, module)?)?;
    module.add_function(wrap_pyfunction!(report_plugin, module)?)?;
    module.add_function(wrap_pyfunction!(plugin_input, module)?)?;
    module.add_function(wrap_pyfunction!(validate_plugin, module)?)?;
    module.add_function(wrap_pyfunction!(plugin_fields, module)?)?;
    module.add_function(wrap_pyfunction!(project_plugin_outputs, module)?)?;
    module.add_function(wrap_pyfunction!(evaluate_plugin, module)?)?;
    module.add_function(wrap_pyfunction!(validate_catalog, module)?)?;
    module.add_function(wrap_pyfunction!(validate_condition, module)?)?;
    module.add_function(wrap_pyfunction!(condition_fields, module)?)?;
    module.add_function(wrap_pyfunction!(condition_matches, module)?)?;
    module.add_function(wrap_pyfunction!(simulate_condition, module)?)?;
    module.add_function(wrap_pyfunction!(compile_sql, module)?)?;
    module.add_function(wrap_pyfunction!(operators_for, module)?)?;
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, record, allow_empty=false, evidence_callback=None))]
fn report_condition(
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
    allow_empty: bool,
    evidence_callback: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let py = condition.py();
    let (condition, catalog, record) = (to_value(condition)?, to_value(catalog)?, to_value(record)?);
    let row = record
        .as_object()
        .ok_or_else(|| PyValueError::new_err("record must be an object"))?;
    from_value(
        py,
        &evaluate_with_callback(py, evidence_callback, |sink| {
            core::report_condition(&condition, &catalog, row, allow_empty, sink)
        })?,
    )
}

#[pyfunction]
#[pyo3(signature = (condition, catalog, reason, allow_empty=false))]
fn skip_condition(
    condition: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    reason: &str,
    allow_empty: bool,
) -> PyResult<Py<PyAny>> {
    let reason = serde_json::from_value(Value::String(reason.into())).map_err(value_error)?;
    from_value(
        condition.py(),
        &core::skip_condition(&to_value(condition)?, &to_value(catalog)?, allow_empty, reason).map_err(core_error)?,
    )
}

#[pyfunction]
#[pyo3(signature = (plan, catalog, record, reply=None, evidence_callback=None))]
fn report_plugin(
    plan: &Bound<'_, PyAny>,
    catalog: &Bound<'_, PyAny>,
    record: &Bound<'_, PyAny>,
    reply: Option<&Bound<'_, PyAny>>,
    evidence_callback: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let py = plan.py();
    let (plan, catalog, record) = (to_value(plan)?, to_value(catalog)?, to_value(record)?);
    let reply = reply.map(to_value).transpose()?;
    from_value(
        py,
        &evaluate_with_callback(py, evidence_callback, |sink| {
            core::report_plugin(&plan, &catalog, &record, reply.as_ref(), sink)
        })?,
    )
}
