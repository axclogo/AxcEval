use axc_eval::{Column, Dialect, compile_sql};
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct SqlFixtures {
    cases: Vec<SqlCase>,
}

#[derive(Deserialize)]
struct SqlCase {
    name: String,
    catalog: Value,
    condition: Value,
    columns: BTreeMap<String, Column>,
    clickhouse: Value,
    duckdb: Value,
}

#[test]
fn sql_fixtures_match_exactly() {
    let fixtures: SqlFixtures = serde_json::from_str(include_str!("../../../fixtures/sql.fixtures.json")).unwrap();
    for case in fixtures.cases {
        for (dialect, expected) in [(Dialect::Clickhouse, case.clickhouse), (Dialect::Duckdb, case.duckdb)] {
            let actual = compile_sql(&case.condition, &case.catalog, dialect, &case.columns, false).unwrap();
            assert_eq!(serde_json::to_value(actual).unwrap(), expected, "{}", case.name);
        }
    }
}

#[test]
fn clickhouse_typed_array_membership_binds_tuple_parts() {
    let catalog = json!({"fields":[{
        "name":"contacts","label":"Contacts","dataType":"typedArray",
        "values":[{"value":"email","label":"Email"}]
    }]});
    let condition = json!({"combinator":"and","not":false,"rules":[{
        "field":"contacts","operator":"hasAny",
        "value":[{"type":"email","value":"a@example.test"}]
    }]});
    let columns = BTreeMap::from([(
        "contacts".to_owned(),
        Column {
            expression: "contacts".to_owned(),
            column_type: "Array(Tuple(String, String))".to_owned(),
        },
    )]);
    let output = compile_sql(&condition, &catalog, Dialect::Clickhouse, &columns, false).unwrap();
    assert!(output.sql.contains("item.1 = {p0:String}"));
    assert!(output.sql.contains("item.2 = {p1:String}"));
    assert_eq!(
        output.params,
        json!({"p0":"email","p1":"a@example.test"}).as_object().unwrap().clone()
    );
}
