use axc_eval::{
    AxcError, condition_fields, evaluate_plugin, matches, plugin_fields, validate_condition, validate_plugin,
};
use serde_json::{Map, Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/fields.fixtures.json")).unwrap()
}

fn expected(case: &Value) -> Result<Vec<String>, AxcError> {
    match case.get("fields") {
        Some(fields) => Ok(serde_json::from_value(fields.clone()).unwrap()),
        None => Err(serde_json::from_value(case["error"].clone()).unwrap()),
    }
}

fn select(record: &Value, fields: &[String]) -> Map<String, Value> {
    fields.iter().map(|name| (name.clone(), record[name].clone())).collect()
}

fn without(record: &Map<String, Value>, name: &str) -> Map<String, Value> {
    let mut row = record.clone();
    row.remove(name);
    row
}

/// Removing a listed field must fail evaluation with a record error for exactly that field.
/// 移除任一列出的字段，求值必须以该字段的记录错误失败。
fn assert_missing(actual: Result<impl std::fmt::Debug, AxcError>, name: &str) {
    match actual {
        Err(AxcError::RecordType { field, .. }) if field == name => {}
        other => panic!("removing {name:?} must fail with its record error, got {other:?}"),
    }
}

/// Runs both plugin phases with the same record, as a host does.
/// 像宿主一样，用同一条记录依次执行插件的两个阶段。
fn run_plugin(plan: &Value, catalog: &Value, record: &Map<String, Value>, result: &Value) -> Result<Value, AxcError> {
    let record = Value::Object(record.clone());
    let start = evaluate_plugin(plan, catalog, &record, None, None)?;
    assert_eq!(start["status"], "needPlugin", "fixture records pass every precondition");
    let reply = json!({"status":"ok","requestId":start["requestId"],"result":result});
    evaluate_plugin(plan, catalog, &record, Some(&reply), None)
}

#[test]
fn condition_fields_match_fixtures_and_evaluation() {
    let f = fixture();
    let (catalog, record) = (&f["catalog"], &f["record"]);
    for case in f["conditions"].as_array().unwrap() {
        let (name, condition, allow_empty) = (&case["name"], &case["condition"], case["allowEmpty"] == true);
        let actual = condition_fields(condition, catalog, allow_empty);
        assert_eq!(actual, expected(case), "{name}");
        let Ok(fields) = actual else {
            let issues = validate_condition(condition, catalog, allow_empty).unwrap();
            assert_eq!(actual, Err(AxcError::ConditionInvalid { issues }), "{name}");
            continue;
        };
        let row = select(record, &fields);
        assert!(matches(condition, catalog, &row, allow_empty, None).is_ok(), "{name}");
        for field in &fields {
            assert_missing(
                matches(condition, catalog, &without(&row, field), allow_empty, None),
                field,
            );
        }
    }
}

#[test]
fn plugin_fields_match_fixtures_and_both_phases() {
    let f = fixture();
    let (catalog, record) = (&f["catalog"], &f["record"]);
    for case in f["plugins"].as_array().unwrap() {
        let (name, plan) = (&case["name"], &case["plan"]);
        let actual = plugin_fields(plan, catalog);
        assert_eq!(actual, expected(case), "{name}");
        let Ok(fields) = actual else {
            assert_eq!(
                actual.unwrap_err(),
                validate_plugin(plan, catalog).unwrap_err(),
                "{name}"
            );
            continue;
        };
        let row = select(record, &fields);
        assert_eq!(
            run_plugin(plan, catalog, &row, &case["result"]).unwrap()["status"],
            "decided",
            "{name}"
        );
        for field in &fields {
            assert_missing(run_plugin(plan, catalog, &without(&row, field), &case["result"]), field);
        }
    }
}

#[test]
fn invalid_catalogs_fail_like_the_validators() {
    let f = fixture();
    let bad = json!({"fields": [{"name": "a", "label": "A"}, {"name": "a", "label": "A"}]});
    let condition = &f["conditions"][0]["condition"];
    let error = condition_fields(condition, &bad, false).unwrap_err();
    assert_eq!(Err(error), validate_condition(condition, &bad, false));
    let plan = &f["plugins"][0]["plan"];
    assert_eq!(
        plugin_fields(plan, &bad),
        validate_plugin(plan, &bad).map(|()| Vec::new())
    );
    let mut reserved = f["catalog"].clone();
    reserved["fields"][0]["name"] = json!("plugin.id");
    assert_eq!(
        plugin_fields(plan, &reserved).unwrap_err(),
        validate_plugin(plan, &reserved).unwrap_err()
    );
}
