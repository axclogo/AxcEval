//! Deterministic evaluation on either side of an external plugin invocation.
//! 对外部插件调用前后两侧做确定性求值。
use crate::error::{AxcError, Issue, PathItem};
use crate::evaluate::validate_record_value;
use crate::evidence::{canonical_json, emit_evidence};
use crate::model::{Catalog, ConditionGroup, DataType, Field};
use crate::{EvaluationEvidence, EvidenceKind, simulate_condition, validate_catalog};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: u32,
    plugin: String,
    #[serde(rename = "config")]
    _config: Map<String, Value>,
    inputs: BTreeMap<String, String>,
    outputs: Vec<Output>,
    precondition: Value,
    postcondition: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    key: String,
    path: String,
    #[serde(rename = "type")]
    kind: Scalar,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Scalar {
    String,
    Number,
    Boolean,
}
impl Scalar {
    fn datatype(self) -> DataType {
        match self {
            Self::String => DataType::String,
            Self::Number => DataType::Number,
            Self::Boolean => DataType::Boolean,
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
enum Reply {
    Ok {
        #[serde(rename = "requestId")]
        request_id: String,
        result: Value,
    },
    Failed {
        #[serde(rename = "requestId")]
        request_id: String,
        error: Value,
    },
}

fn issue(code: &str, path: Vec<PathItem>, detail: impl Into<Value>) -> AxcError {
    AxcError::DecisionInvalid {
        issues: vec![Issue::new(code, path).param("detail", detail)],
    }
}
fn identifier(s: &str) -> bool {
    let mut chars = s.bytes();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
enum Segment<'a> {
    Key(&'a str),
    Index(usize),
}
fn path(source: &str) -> Option<Vec<Segment<'_>>> {
    let mut rest = source.strip_prefix('$')?;
    let mut segments = Vec::new();
    while !rest.is_empty() {
        if let Some(key) = rest.strip_prefix('.') {
            let end = key.find(['.', '[']).unwrap_or(key.len());
            if !identifier(&key[..end]) {
                return None;
            }
            segments.push(Segment::Key(&key[..end]));
            rest = &key[end..];
        } else {
            let (index, tail) = rest.strip_prefix('[')?.split_once(']')?;
            if !index.bytes().all(|c| c.is_ascii_digit()) || (index.len() > 1 && index.starts_with('0')) {
                return None;
            }
            segments.push(Segment::Index(index.parse().ok()?));
            rest = tail;
        }
    }
    Some(segments)
}
struct Projection<'a> {
    key: &'a str,
    kind: Scalar,
    segments: Vec<Segment<'a>>,
}
fn projections(outputs: &[Output], ai: bool) -> Result<Vec<Projection<'_>>, AxcError> {
    let mut names = HashSet::new();
    outputs
        .iter()
        .enumerate()
        .map(|(i, o)| {
            if !identifier(&o.key) || (ai && o.key == "text") || !names.insert(&o.key) {
                return Err(issue(
                    "outputName",
                    vec!["outputs".into(), i.into(), "key".into()],
                    o.key.clone(),
                ));
            }
            let segments = path(&o.path).ok_or_else(|| {
                issue(
                    "jsonPath",
                    vec!["outputs".into(), i.into(), "path".into()],
                    o.path.clone(),
                )
            })?;
            Ok(Projection {
                key: &o.key,
                kind: o.kind,
                segments,
            })
        })
        .collect()
}
fn extract(ai: bool, specs: &[Projection<'_>], raw: &Value) -> Result<Map<String, Value>, AxcError> {
    let mut fields = Map::new();
    let parsed;
    let source = if ai {
        let text = raw
            .as_str()
            .ok_or_else(|| issue("type", vec!["result".into()], "AI text"))?;
        fields.insert("text".into(), raw.clone());
        parsed = match serde_json::from_str::<Value>(text) {
            Ok(value) => value,
            Err(_) => return Ok(fields),
        };
        &parsed
    } else {
        raw
    };
    for spec in specs {
        let value = spec
            .segments
            .iter()
            .try_fold(source, |value, s| match s {
                Segment::Key(k) => value.get(*k),
                Segment::Index(i) => value.get(*i),
            })
            .ok_or_else(|| {
                issue(
                    "missingOutput",
                    vec!["outputs".into(), spec.key.into()],
                    "path has no value",
                )
            })?;
        let valid = match spec.kind {
            Scalar::String => value.is_string(),
            Scalar::Boolean => value.is_boolean(),
            Scalar::Number => value.is_number(),
        };
        if !valid {
            return Err(issue(
                "type",
                vec!["outputs".into(), spec.key.into()],
                spec.kind.datatype().as_str(),
            ));
        }
        fields.insert(spec.key.into(), value.clone());
    }
    Ok(fields)
}
/// Extract typed values for a preview using the same single-value JSONPath implementation as evaluation.
/// 预览时与求值共用同一套单值 JSONPath 实现来提取带类型的值。
pub fn project_plugin_outputs(plugin: &str, outputs: &Value, raw: &Value) -> Result<Value, AxcError> {
    let specs: Vec<Output> =
        serde_json::from_value(outputs.clone()).map_err(|e| issue("type", vec!["outputs".into()], e.to_string()))?;
    Ok(Value::Object(extract(
        plugin == "ai",
        &projections(&specs, plugin == "ai")?,
        raw,
    )?))
}
fn field(key: &str, data_type: DataType) -> Field {
    Field {
        name: format!("plugin.{key}"),
        label: key.into(),
        data_type,
        description: None,
        disabled: false,
        values: None,
        operators: None,
        value_sources: Some(vec!["value".into(), "field".into()]),
    }
}
fn check_inputs(inputs: &BTreeMap<String, String>, c: &Catalog) -> Result<(), AxcError> {
    for (key, name) in inputs {
        if !identifier(key) || !c.fields.iter().any(|f| !f.disabled && &f.name == name) {
            return Err(issue(
                "inputField",
                vec!["inputs".into(), key.clone().into()],
                name.clone(),
            ));
        }
    }
    Ok(())
}
fn select_inputs(
    inputs: &BTreeMap<String, String>,
    catalog: &Catalog,
    row: &Map<String, Value>,
) -> Result<Map<String, Value>, AxcError> {
    let mut input = Map::new();
    for (key, name) in inputs {
        let f = catalog
            .fields
            .iter()
            .find(|f| &f.name == name)
            .expect("validated input field");
        validate_record_value(f, row.get(name))?;
        input.insert(key.clone(), row[name].clone());
    }
    Ok(input)
}
/// Resolve the input bindings for a standalone plugin test, before output mappings exist.
/// 为独立的插件测试解析输入绑定（此时尚无输出映射）。
pub fn plugin_input(bindings: &Value, catalog: &Value, record: &Value) -> Result<Value, AxcError> {
    let inputs =
        serde_json::from_value(bindings.clone()).map_err(|e| issue("type", vec!["inputs".into()], e.to_string()))?;
    let c = validate_catalog(catalog)?;
    check_inputs(&inputs, &c)?;
    let row = record
        .as_object()
        .ok_or_else(|| issue("type", vec!["record".into()], "object"))?;
    Ok(Value::Object(select_inputs(&inputs, &c, row)?))
}
fn checked(plan: &Value, catalog: &Value) -> Result<(Plan, Catalog), AxcError> {
    let p: Plan =
        serde_json::from_value(plan.clone()).map_err(|e| issue("type", vec!["plan".into()], e.to_string()))?;
    if p.version != 1 || p.plugin.trim().is_empty() {
        return Err(issue(
            "option",
            vec!["plan".into()],
            "expected version 1 and a plugin identifier",
        ));
    }
    let mut c = validate_catalog(catalog)?;
    if c.fields.iter().any(|f| f.name.starts_with("plugin.")) {
        return Err(issue("reservedField", vec!["fields".into()], "plugin."));
    }
    check_inputs(&p.inputs, &c)?;
    let validate = |part: &str, rule: &Value, c: &Catalog| {
        let mut issues = crate::validate::validate_condition_typed(rule, c, false);
        for i in &mut issues {
            i.path.insert(0, part.into());
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(AxcError::DecisionInvalid { issues })
        }
    };
    if !p.precondition.is_null() {
        validate("precondition", &p.precondition, &c)?;
    }
    let ai = p.plugin == "ai";
    for o in projections(&p.outputs, ai)? {
        c.fields.push(field(o.key, o.kind.datatype()));
    }
    if ai {
        c.fields.push(field("text", DataType::String));
    }
    validate("postcondition", &p.postcondition, &c)?;
    Ok((p, c))
}
/// Validate the persisted plan and both gates without calling a plugin.
/// 校验已持久化的方案及前后两个门，不调用插件。
pub fn validate_plugin(plan: &Value, catalog: &Value) -> Result<(), AxcError> {
    checked(plan, catalog).map(|_| ())
}

/// Lists the original record fields the host must supply to [`evaluate_plugin`] for this plan.
///
/// Both phases receive the same record, because the request identity covers it, so the list joins precondition
/// fields, input sources and postcondition fields in that order without duplicates. Plugin outputs are excluded:
/// the engine supplies them. Invalid input returns the same structured errors as [`validate_plugin`].
/// 列出宿主调用 [`evaluate_plugin`] 时必须提供的原始字段。两个阶段使用同一条记录（请求标识覆盖记录），因此按前置条件字段、
/// 输入来源字段、后置条件字段的顺序合并去重；插件输出由引擎提供，不在其中。非法输入返回与 [`validate_plugin`] 相同的结构化错误。
pub fn plugin_fields(plan: &Value, catalog: &Value) -> Result<Vec<String>, AxcError> {
    let (p, _) = checked(plan, catalog)?;
    let gate = |value: &Value| -> ConditionGroup {
        serde_json::from_value(value.clone()).expect("validated plugin gate must deserialize into ConditionGroup")
    };
    let pre = (!p.precondition.is_null()).then(|| gate(&p.precondition));
    let post = gate(&p.postcondition);
    // Output fields live in the reserved `plugin.` namespace, which validation keeps out of the original catalog.
    // 输出字段位于保留的 `plugin.` 命名空间，校验保证原始目录中不存在该前缀。
    let post_fields = post
        .referenced_fields()
        .into_iter()
        .filter(|name| !name.starts_with("plugin."));
    let mut seen = HashSet::new();
    Ok(pre
        .iter()
        .flat_map(ConditionGroup::referenced_fields)
        .chain(p.inputs.values().map(String::as_str))
        .chain(post_fields)
        .filter(|name| seen.insert(*name))
        .map(str::to_owned)
        .collect())
}
/// Run a gate or complete a correlated request. All plugin execution and I/O belong to the caller.
/// 执行一个门或完成一次带关联的请求；插件的执行与 I/O 全部由调用方负责。
pub fn evaluate_plugin(
    plan: &Value,
    catalog: &Value,
    record: &Value,
    reply: Option<&Value>,
    evidence: Option<&mut dyn FnMut(&EvaluationEvidence)>,
) -> Result<Value, AxcError> {
    plugin_attempt([plan, catalog, record], reply, evidence, false)
}

/// Run the same plugin protocol with render-ready pre/post condition reports.
/// 使用同一插件协议求值，前后置条件返回可渲染报告。
pub fn report_plugin(
    plan: &Value,
    catalog: &Value,
    record: &Value,
    reply: Option<&Value>,
    evidence: Option<&mut dyn FnMut(&EvaluationEvidence)>,
) -> Result<Value, AxcError> {
    plugin_attempt([plan, catalog, record], reply, evidence, true)
}

fn plugin_attempt(
    values: [&Value; 3],
    reply: Option<&Value>,
    evidence: Option<&mut dyn FnMut(&EvaluationEvidence)>,
    report: bool,
) -> Result<Value, AxcError> {
    let [plan, catalog, record] = values;
    let result = run_plugin(values, reply, report);
    emit_evidence(
        EvidenceKind::Plugin,
        || {
            let mut input = json!({"plan":plan,"catalog":catalog,"record":record,"reply":reply});
            if report {
                input["operation"] = json!("report");
            }
            input
        },
        &result,
        evidence,
    );
    result
}

fn gate(condition: &Value, catalog: &Value, row: &Map<String, Value>, report: bool) -> Result<Value, AxcError> {
    if report {
        crate::report_condition(condition, catalog, row, false, None).map(|value| json!(value))
    } else {
        simulate_condition(condition, catalog, row, false, None).map(|value| json!(value))
    }
}

fn run_plugin(values: [&Value; 3], reply: Option<&Value>, report: bool) -> Result<Value, AxcError> {
    let [plan, catalog, record] = values;
    let (p, post_catalog) = checked(plan, catalog)?;
    let row = record
        .as_object()
        .ok_or_else(|| issue("type", vec!["record".into()], "object"))?;
    let pre = if p.precondition.is_null() {
        None
    } else {
        Some(gate(&p.precondition, catalog, row, report)?)
    };
    if pre.as_ref().is_some_and(|t| t["matched"] == false) {
        if reply.is_some() {
            return Err(issue("requestMismatch", vec!["reply".into()], "precondition skipped"));
        }
        return pending_report(json!({"status":"skipped","pre":pre}), &p, &post_catalog, report);
    }
    let input = select_inputs(&p.inputs, &post_catalog, row)?;
    let request_id = format!(
        "{:x}",
        Sha256::digest(canonical_json(&json!([plan, catalog, record])).as_bytes())
    );
    let Some(reply) = reply else {
        return pending_report(
            json!({"status":"needPlugin","requestId":request_id,"input":input,"pre":pre}),
            &p,
            &post_catalog,
            report,
        );
    };
    let raw = checked_reply(reply, &request_id)?;
    let (mapped, post_row) = post_record(&p, row, raw)?;
    let post = gate(&p.postcondition, &json!(post_catalog), &post_row, report)?;
    let mut result = json!({"status":"decided","requestId":request_id,"pre":pre,"post":post,"matched":post["matched"],"outputs":mapped});
    if report {
        result["schemaVersion"] = json!(1);
    }
    Ok(result)
}

fn checked_reply(reply: &Value, request_id: &str) -> Result<Value, AxcError> {
    let reply: Reply =
        serde_json::from_value(reply.clone()).map_err(|e| issue("type", vec!["reply".into()], e.to_string()))?;
    let (id, result) = match reply {
        Reply::Ok { request_id, result } => (request_id, Ok(result)),
        Reply::Failed { request_id, error } => (request_id, Err(error)),
    };
    if id != request_id {
        return Err(issue("requestMismatch", vec!["requestId".into()], id));
    }
    result.map_err(|e| issue("pluginFailed", vec!["plugin".into()], e))
}

fn post_record(p: &Plan, row: &Map<String, Value>, raw: Value) -> Result<(Value, Map<String, Value>), AxcError> {
    let ai = p.plugin == "ai";
    let mapped = extract(ai, &projections(&p.outputs, ai)?, &raw)?;
    let mut post_row = row.clone();
    // An unavailable AI JSON source is empty for condition operators. The projection itself preserves absence.
    // AI 的 JSON 来源不可用时，对条件运算符视为空；投影本身保留缺失状态。
    for o in &p.outputs {
        post_row.insert(
            format!("plugin.{}", o.key),
            mapped.get(&o.key).cloned().unwrap_or(Value::Null),
        );
    }
    if ai {
        post_row.insert("plugin.text".into(), raw);
    }
    Ok((json!(mapped), post_row))
}

fn pending_report(mut result: Value, p: &Plan, catalog: &Catalog, report: bool) -> Result<Value, AxcError> {
    if report {
        let reason = if result["status"] == "skipped" {
            crate::ReportSkipReason::PreconditionFailed
        } else {
            crate::ReportSkipReason::AwaitingPlugin
        };
        result["schemaVersion"] = json!(1);
        result["post"] = json!(crate::skip_condition(&p.postcondition, &json!(catalog), false, reason)?);
    }
    Ok(result)
}
