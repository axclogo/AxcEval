//! The built-in operator list is a public protocol: `fixtures/operators.json` is its single source of truth.
//! 内置运算符清单是对外协议：`fixtures/operators.json` 是唯一权威来源。
use axc_eval::{Operator, operators_for};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
const FIXTURE: &str = "fixtures/operators.json";
const OPTIONS: &str = r#"[{"value":"a","label":"A"}]"#;
fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../").join(FIXTURE)
}
/// One representative field per catalog shape, in the order the fixture lists them.
/// 每种目录形态一个代表字段，顺序与 fixture 一致。
fn shapes() -> Vec<(&'static str, Value)> {
    let options: Value = serde_json::from_str(OPTIONS).unwrap();
    let field = |data_type: &str, values: Option<&Value>| {
        let mut field = json!({"name": "f", "label": "F", "dataType": data_type});
        if let Some(values) = values {
            field["values"] = values.clone();
        }
        field
    };
    vec![
        ("string", field("string", None)),
        ("number", field("number", None)),
        ("date", field("date", None)),
        ("datetime", field("datetime", None)),
        ("boolean", field("boolean", None)),
        ("enum", field("enum", Some(&options))),
        ("array", field("array", None)),
        ("arrayWithValues", field("array", Some(&options))),
        ("typedArray", field("typedArray", None)),
        ("object", field("object", None)),
    ]
}
fn current() -> Vec<(&'static str, Vec<Operator>)> {
    shapes()
        .into_iter()
        .map(|(name, field)| (name, operators_for(&serde_json::from_value(field).unwrap())))
        .collect()
}
fn render() -> String {
    let mut root = Map::new();
    for (name, operators) in current() {
        let items = operators
            .iter()
            .map(|operator| json!({"name": operator.name, "valueShape": operator.value_shape}))
            .collect();
        root.insert(name.to_owned(), Value::Array(items));
    }
    format!("{}\n", serde_json::to_string_pretty(&Value::Object(root)).unwrap())
}
#[test]
fn operators_for_matches_the_frozen_protocol_file() {
    let expected = std::fs::read_to_string(fixture_path()).expect("fixtures/operators.json must exist");
    let expected: Value = serde_json::from_str(&expected).unwrap();
    let actual: Value = serde_json::from_str(&render()).unwrap();
    assert!(
        expected == actual,
        "operators_for no longer matches fixtures/operators.json. This file is a public protocol consumed by UIKit. \
         Update the fixture (cargo test -p axc-eval --test operators_protocol regenerate -- --ignored) and \
         document the change in CHANGELOG.md.\nexpected: {expected}\nactual: {actual}"
    );
    let keys: Vec<_> = expected.as_object().unwrap().keys().cloned().collect();
    let order: Vec<_> = shapes().into_iter().map(|(name, _)| name.to_owned()).collect();
    assert_eq!(keys, order, "data type order differs");
}
#[test]
fn fixture_file_is_canonically_formatted() {
    // Git may check the file out with CRLF line endings on Windows; only the content layout matters.
    // Windows 上 Git 可能以 CRLF 检出该文件；这里只比较内容排版。
    let text = std::fs::read_to_string(fixture_path()).unwrap().replace("\r\n", "\n");
    assert_eq!(
        text,
        render(),
        "run the regenerate test to normalize fixtures/operators.json"
    );
}
#[test]
#[ignore = "writes fixtures/operators.json; run explicitly after an intentional operator change"]
fn regenerate() {
    std::fs::write(fixture_path(), render()).unwrap();
}
