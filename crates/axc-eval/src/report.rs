use crate::catalog::{field_map, operators_for};
use crate::evaluate::simulate_validated;
use crate::evidence::emit_evidence;
use crate::model::{Catalog, ConditionGroup, ConditionNode, ConditionRule, DataType, Field, OperatorShape};
use crate::validate::checked_condition;
use crate::{AxcError, ConditionTrace, DecisiveRule, EvaluationEvidence, EvidenceKind, PathItem};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Reasons supplied by the host for a condition that was never scheduled.
/// 宿主提供的条件未被调度原因；不代表条件求值失败。
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportSkipReason {
    EarlierBranchMatched,
    UpstreamFailed,
    NotSelected,
    PreconditionFailed,
    AwaitingPlugin,
}

/// A versioned, self-contained presentation of the actual condition execution.
/// 带版本的条件执行展示数据，仅包含真实执行的结果。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionReport {
    pub schema_version: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched: Option<bool>,
    pub trace: ReportNode,
    pub decisive_rules: Vec<DecisiveRule>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ReportState {
    Matched,
    NotMatched,
    Skipped { reason: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportOperands {
    pub actual: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<Value>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ReportNode {
    Group {
        path: Vec<PathItem>,
        combinator: String,
        negated: bool,
        #[serde(flatten)]
        state: ReportState,
        #[serde(skip_serializing_if = "Option::is_none")]
        raw_matched: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        short_circuit_at: Option<usize>,
        children: Vec<ReportNode>,
    },
    Rule {
        path: Vec<PathItem>,
        field: String,
        label: String,
        data_type: DataType,
        operator: String,
        value_source: String,
        value: Value,
        #[serde(flatten)]
        state: ReportState,
        #[serde(skip_serializing_if = "Option::is_none")]
        operands: Option<Box<ReportOperands>>,
    },
}

/// Evaluate once through the simulation engine, then project a render-ready report.
/// 通过模拟引擎求值一次，再投影为可直接渲染的报告；错误仍直接返回。
pub fn report_condition(
    condition: &Value,
    catalog: &Value,
    record: &Map<String, Value>,
    allow_empty: bool,
    evidence: Option<&mut dyn FnMut(&EvaluationEvidence)>,
) -> Result<ConditionReport, AxcError> {
    let result = crate::validate_catalog(catalog)
        .map_err(AxcError::from)
        .and_then(|catalog| {
            let group = checked_condition(condition, &catalog, allow_empty)?;
            let simulation = simulate_validated(&group, &catalog, record)?;
            let view = ReportView {
                fields: field_map(&catalog),
                record: Some(record),
            };
            Ok(ConditionReport {
                schema_version: 1,
                matched: Some(simulation.matched),
                trace: view.group(&group, &[], Some(&simulation.trace), None),
                decisive_rules: simulation.decisive_rules,
            })
        });
    emit_evidence(
        EvidenceKind::Condition,
        || {
            json!({"operation":"report", "condition":condition, "catalog":catalog,
            "record":record, "allowEmpty":allow_empty})
        },
        &result,
        evidence,
    );
    result
}

/// Describe an unscheduled tree without reading a record or evaluating its rules.
/// 描述未被调度的完整条件树，不读取记录、不执行规则；仍严格校验配置。
pub fn skip_condition(
    condition: &Value,
    catalog: &Value,
    allow_empty: bool,
    reason: ReportSkipReason,
) -> Result<ConditionReport, AxcError> {
    let catalog: Catalog = crate::validate_catalog(catalog)?;
    let group = checked_condition(condition, &catalog, allow_empty)?;
    let reason = serde_json::to_value(reason).expect("skip reason serializes as a string");
    let view = ReportView {
        fields: field_map(&catalog),
        record: None,
    };
    Ok(ConditionReport {
        schema_version: 1,
        matched: None,
        trace: view.group(&group, &[], None, reason.as_str()),
        decisive_rules: Vec::new(),
    })
}

struct ReportView<'a> {
    fields: HashMap<&'a str, &'a Field>,
    record: Option<&'a Map<String, Value>>,
}

fn state(trace: Option<&ConditionTrace>, inherited: Option<&str>) -> ReportState {
    match trace {
        Some(ConditionTrace::Group { matched, .. } | ConditionTrace::Rule { matched, .. }) => {
            if *matched {
                ReportState::Matched
            } else {
                ReportState::NotMatched
            }
        }
        Some(ConditionTrace::Skipped { reason, .. }) => ReportState::Skipped {
            reason: match reason {
                crate::simulation::SkipReason::AndShortCircuit => "andShortCircuit",
                crate::simulation::SkipReason::OrShortCircuit => "orShortCircuit",
            }
            .into(),
        },
        None => ReportState::Skipped {
            reason: inherited.expect("untraced nodes inherit a skip reason").into(),
        },
    }
}

impl ReportView<'_> {
    fn group(
        &self,
        group: &ConditionGroup,
        path: &[PathItem],
        trace: Option<&ConditionTrace>,
        reason: Option<&str>,
    ) -> ReportNode {
        let state = state(trace, reason);
        let reason = match &state {
            ReportState::Skipped { reason } => Some(reason.as_str()),
            _ => None,
        };
        let (raw_matched, short_circuit_at, traces) = match trace {
            Some(ConditionTrace::Group {
                raw_matched,
                short_circuit_at,
                children,
                ..
            }) => (Some(*raw_matched), *short_circuit_at, Some(children)),
            _ => (None, None, None),
        };
        let children = group
            .rules
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let mut path = path.to_vec();
                path.extend(["rules".into(), index.into()]);
                let trace = traces.map(|children| &children[index]);
                match node {
                    ConditionNode::Group(child) => self.group(child, &path, trace, reason),
                    ConditionNode::Rule(rule) => self.rule(rule, path, trace, reason),
                }
            })
            .collect();
        ReportNode::Group {
            path: path.to_vec(),
            combinator: group.combinator.clone(),
            negated: group.not,
            state,
            raw_matched,
            short_circuit_at,
            children,
        }
    }

    fn rule(
        &self,
        rule: &ConditionRule,
        path: Vec<PathItem>,
        trace: Option<&ConditionTrace>,
        reason: Option<&str>,
    ) -> ReportNode {
        let field = self.fields[rule.field.as_str()];
        let state = state(trace, reason);
        let operands = (!matches!(state, ReportState::Skipped { .. })).then(|| {
            let record = self.record.expect("evaluated reports have a validated record");
            let shape = operators_for(field)
                .into_iter()
                .find(|op| op.name == rule.operator)
                .expect("validated rule has a declared operator")
                .value_shape;
            let expected = (!matches!(shape, OperatorShape::None)).then(|| {
                if rule.value_source.as_deref() == Some("field") {
                    record[rule.value.as_str().expect("validated reference is a string")].clone()
                } else {
                    rule.value.clone()
                }
            });
            Box::new(ReportOperands {
                actual: record[&rule.field].clone(),
                expected,
            })
        });
        ReportNode::Rule {
            path,
            field: rule.field.clone(),
            label: field.label.clone(),
            data_type: field.data_type,
            operator: rule.operator.clone(),
            value_source: rule.value_source.as_deref().unwrap_or("value").into(),
            value: rule.value.clone(),
            state,
            operands,
        }
    }
}
