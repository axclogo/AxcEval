//! String fields support `containsAny` / `containsAll` with the same word-list rules as array fields.
//! 字符串字段的 `containsAny` / `containsAll` 与数组字段使用相同的词表规则。
use axc_eval::{AxcError, matches, validate_condition};
use serde_json::{Map, Value, json};

fn catalog() -> Value {
    json!({"fields":[{"name":"text","label":"Text"}]})
}

fn record(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

fn rule(operator: &str, value: Value) -> Value {
    json!({"combinator":"and","not":false,"rules":[{"field":"text","operator":operator,"value":value}]})
}

fn issue_codes(condition: &Value) -> Vec<String> {
    validate_condition(condition, &catalog(), false)
        .unwrap()
        .iter()
        .map(|issue| {
            serde_json::to_value(issue).unwrap()["code"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

#[test]
fn matches_substrings_ignoring_case() {
    let hello = record(json!({"text":"Hello World"}));
    for (operator, words, expected) in [
        ("containsAny", json!(["zzz", "WORLD"]), true),
        ("containsAny", json!(["zzz", "yyy"]), false),
        ("containsAny", json!(["lo wo"]), true),
        ("containsAll", json!(["hello", "WoRlD"]), true),
        ("containsAll", json!(["hello", "zzz"]), false),
    ] {
        assert_eq!(
            matches(&rule(operator, words.clone()), &catalog(), &hello, false, None),
            Ok(expected),
            "{operator} {words}"
        );
    }
}

#[test]
fn never_matches_null_or_empty_values() {
    for operator in ["containsAny", "containsAll"] {
        let condition = rule(operator, json!(["a"]));
        for input in [json!({"text":null}), json!({"text":""})] {
            assert_eq!(matches(&condition, &catalog(), &record(input), false, None), Ok(false));
        }
        assert!(matches!(
            matches(&condition, &catalog(), &record(json!({})), false, None),
            Err(AxcError::RecordType { .. })
        ));
    }
}

#[test]
fn validates_the_word_list() {
    for operator in ["containsAny", "containsAll"] {
        assert_eq!(issue_codes(&rule(operator, json!([]))), ["empty"]);
        assert_eq!(issue_codes(&rule(operator, json!([1]))), ["type"]);
        assert_eq!(issue_codes(&rule(operator, json!(["a", null]))), ["type"]);
        assert_eq!(issue_codes(&rule(operator, json!(["  "]))), ["required"]);
        assert_eq!(issue_codes(&rule(operator, json!(["a", "a"]))), ["duplicate"]);
        assert_eq!(issue_codes(&rule(operator, json!("a"))), ["type"]);
        assert!(issue_codes(&rule(operator, json!(["a", "b"]))).is_empty());
    }
}
