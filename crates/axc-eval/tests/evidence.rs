use axc_eval::{AxcError, EvaluationEvidence, EvidenceKind, EvidenceOutcome, matches};
use serde_json::{Map, Value, json};

fn catalog() -> Value {
    json!({"fields":[
        {"name":"text","label":"Text"},
        {"name":"score","label":"Score","dataType":"number"}
    ]})
}

fn record() -> Map<String, Value> {
    json!({"text":"example","score":2}).as_object().unwrap().clone()
}

fn capture<T>(run: impl FnOnce(&mut dyn FnMut(&EvaluationEvidence)) -> T) -> (T, Vec<EvaluationEvidence>) {
    let mut evidence = Vec::new();
    let result = run(&mut |item| evidence.push(item.clone()));
    (result, evidence)
}

#[test]
fn fixed_conditions_emit_success_and_error_snapshots_once() {
    let condition = json!({"combinator":"and","not":false,"rules":[
        {"field":"score","operator":">=","value":1}
    ]});
    let (result, evidence) = capture(|sink| matches(&condition, &catalog(), &record(), false, Some(sink)));
    assert_eq!(result, Ok(true));
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].kind, EvidenceKind::Condition);
    assert!(matches!(
        evidence[0].outcome,
        EvidenceOutcome::Succeeded {
            result: Value::Bool(true)
        }
    ));

    let (_, repeated) = capture(|sink| matches(&condition, &catalog(), &record(), false, Some(sink)));
    assert_eq!(evidence[0].snapshot_id, repeated[0].snapshot_id);

    let invalid = json!({"combinator":"and","not":false,"rules":[
        {"field":"missing","operator":"=","value":"x"}
    ]});
    let (result, evidence) = capture(|sink| matches(&invalid, &catalog(), &record(), false, Some(sink)));
    assert!(matches!(result, Err(AxcError::ConditionInvalid { .. })));
    assert!(matches!(evidence[0].outcome, EvidenceOutcome::Failed { .. }));
}
