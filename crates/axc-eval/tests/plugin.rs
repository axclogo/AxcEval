use axc_eval::{evaluate_plugin, project_plugin_outputs, validate_plugin};
use serde_json::{Value, json};
fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/plugin.json")).unwrap()
}
#[test]
fn phases_and_evidence() {
    let f = fixture();
    let (p, c, r) = (&f["plan"], &f["catalog"], &f["record"]);
    let mut snapshots = vec![];
    let mut sink = |s: &axc_eval::EvaluationEvidence| snapshots.push(s.clone());
    let start = evaluate_plugin(p, c, r, None, Some(&mut sink)).unwrap();
    assert_eq!(start["input"], axc_eval::plugin_input(&p["inputs"], c, r).unwrap());
    for (b, row) in [(json!(3), r.clone()), (json!({}), Value::Null)] {
        assert!(axc_eval::plugin_input(&b, c, &row).is_err());
    }
    assert_eq!(start["input"], json!({"item":"sample"}));
    let reply = json!({"requestId":start["requestId"],"status":"ok","result":f["result"]});
    let done = evaluate_plugin(p, c, r, Some(&reply), Some(&mut sink)).unwrap();
    assert_eq!(done["matched"], true);
    assert_eq!(done["outputs"], json!({"score":86}));
    assert_eq!(done["post"]["decisiveRules"][0]["path"], json!(["rules", 0]));
    for invalid in [
        json!({}),
        json!({"requestId":"other","status":"ok","result":true}),
        json!({"requestId":start["requestId"],"status":"failed","error":"network"}),
    ] {
        assert!(evaluate_plugin(p, c, r, Some(&invalid), Some(&mut sink)).is_err());
    }
    assert_eq!(snapshots.len(), 5);
    let mut row = r.clone();
    row["enabled"] = json!(false);
    assert_eq!(evaluate_plugin(p, c, &row, None, None).unwrap()["status"], "skipped");
    assert!(evaluate_plugin(p, c, &row, Some(&reply), None).is_err());
    assert!(evaluate_plugin(p, c, &Value::Null, None, None).is_err());
    let mut ai = p.clone();
    ai["plugin"] = json!("ai");
    ai["precondition"] = Value::Null;
    ai["postcondition"] = json!({"combinator":"or","not":false,"rules":[{"field":"plugin.text","operator":"contains","value":"review"},p["postcondition"]["rules"][0]]});
    let start = evaluate_plugin(&ai, c, r, None, None).unwrap();
    let plain = json!({"status":"ok","requestId":start["requestId"],"result":"requires review"});
    let done = evaluate_plugin(&ai, c, r, Some(&plain), None).unwrap();
    assert_eq!(done["matched"], true);
    assert_eq!(done["outputs"], json!({"text":"requires review"}));
    assert!(evaluate_plugin(p, c, &json!({"enabled":true}), None, None).is_err());
}
#[test]
fn schema_and_paths() {
    let f = fixture();
    let (p, c) = (&f["plan"], &f["catalog"]);
    validate_plugin(p, c).unwrap();
    for (key, value) in [
        ("version", json!(7)),
        ("plugin", json!(" ")),
        ("inputs", json!({"unknown":"missing"})),
        ("inputs", json!({"-":"id"})),
        ("precondition", json!({})),
        ("postcondition", Value::Null),
        ("bad", json!(true)),
    ] {
        let mut v = p.clone();
        v[key] = value;
        assert!(validate_plugin(&v, c).is_err());
    }
    let mut bad = c.clone();
    bad["fields"][0]["name"] = json!("plugin.x");
    assert!(validate_plugin(p, &bad).is_err());
    for path in [
        "", "item", "$.*", "$.a-b", "$[01]", "$[]", "$[-1]", "$[1:3]", "$[0", "$.a[100]", "$.no", "$..x",
    ] {
        let spec = json!([{"key":"v","path":path,"type":"string"}]);
        assert!(
            project_plugin_outputs("http", &spec, &json!({"a":[]})).is_err(),
            "{path}"
        );
    }
    for (kind, value) in [("string", json!("")), ("number", json!(0)), ("boolean", json!(false))] {
        let spec = json!([{"key":"v","path":"$","type":kind}]);
        assert_eq!(project_plugin_outputs("http", &spec, &value).unwrap()["v"], value);
        assert!(project_plugin_outputs("http", &spec, &Value::Null).is_err());
    }
    for spec in [
        json!(true),
        json!([{"key":"text","path":"$","type":"string"}]),
        json!([{"key":"","path":"$","type":"number"}]),
        json!([p["outputs"][0], p["outputs"][0]]),
    ] {
        assert!(project_plugin_outputs("ai", &spec, &json!("{}")).is_err());
    }
    assert!(project_plugin_outputs("ai", &json!([]), &json!(false)).is_err());
    assert_eq!(
        project_plugin_outputs("ai", &p["outputs"], &json!(f["result"].to_string())).unwrap()["score"],
        86
    );
}

#[test]
fn frozen_plugin_issue_codes_and_paths() {
    let f = fixture();
    let cases: Value = serde_json::from_str(include_str!("../../../fixtures/plugin-errors.json")).unwrap();
    for case in cases["cases"].as_array().unwrap() {
        let mut p = f["plan"].clone();
        let mut c = f["catalog"].clone();
        let error = match case["operation"].as_str().unwrap() {
            "validate" => {
                for (key, value) in case["patch"].as_object().unwrap() {
                    p[key] = value.clone();
                }
                validate_plugin(&p, &c).unwrap_err()
            }
            "catalog" => {
                c["fields"][0]["name"] = json!("plugin.original");
                validate_plugin(&p, &c).unwrap_err()
            }
            "project" => project_plugin_outputs("http", &case["outputs"], &case["result"]).unwrap_err(),
            "reply" => {
                let request = evaluate_plugin(&p, &c, &f["record"], None, None).unwrap();
                let mut reply = case["reply"].clone();
                if reply.get("requestId").is_none() {
                    reply["requestId"] = request["requestId"].clone();
                }
                evaluate_plugin(&p, &c, &f["record"], Some(&reply), None).unwrap_err()
            }
            other => panic!("unknown fixture operation {other}"),
        };
        let error = serde_json::to_value(error).unwrap();
        assert_eq!(error["kind"], "decisionInvalid");
        assert_eq!(error["issues"][0]["code"], case["name"]);
        assert_eq!(error["issues"][0]["path"], case["path"]);
        if case["name"] == "pluginFailed" {
            assert_eq!(error["issues"][0]["params"]["detail"], case["reply"]["error"]);
        }
    }
}

#[test]
fn ai_empty_json_semantics_are_explicit_and_errors_are_evidenced() {
    let f = fixture();
    let mut p = f["plan"].clone();
    p["plugin"] = json!("ai");
    p["postcondition"]["rules"] = json!([{"field":"plugin.score","operator":"null","value":null}]);
    let request = evaluate_plugin(&p, &f["catalog"], &f["record"], None, None).unwrap();
    let mut reply = json!({"status":"ok","requestId":request["requestId"],"result":"not JSON"});
    let done = evaluate_plugin(&p, &f["catalog"], &f["record"], Some(&reply), None).unwrap();
    assert_eq!(done["matched"], true);
    assert!(done["outputs"].get("score").is_none());
    reply["result"] = json!("{}");
    let mut snapshots = vec![];
    let mut sink = |s: &axc_eval::EvaluationEvidence| snapshots.push(serde_json::to_value(s).unwrap());
    assert!(evaluate_plugin(&p, &f["catalog"], &f["record"], Some(&reply), Some(&mut sink)).is_err());
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0]["kind"], "plugin");
    assert_eq!(snapshots[0]["input"]["reply"], reply);
    assert_eq!(snapshots[0]["outcome"]["status"], "failed");
}
