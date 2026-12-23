use axc_eval::{
    ReportSkipReason, evaluate_plugin, report_condition, report_plugin, simulate_condition, skip_condition,
};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/report.fixtures.json")).unwrap()
}

#[test]
fn reports_freeze_values_paths_and_recursive_skips() {
    let f = fixture();
    let mut evidence = Vec::new();
    let report = report_condition(
        &f["condition"],
        &f["catalog"],
        f["record"].as_object().unwrap(),
        false,
        Some(&mut |snapshot| evidence.push(snapshot.clone())),
    )
    .unwrap();
    assert_eq!(json!(report), f["expected"]);
    assert_eq!(evidence.len(), 1);
    assert_eq!(json!(evidence[0])["input"]["operation"], "report");
    assert_eq!(json!(evidence[0])["outcome"]["result"], f["expected"]);
    let skipped = skip_condition(
        &f["condition"],
        &f["catalog"],
        false,
        ReportSkipReason::EarlierBranchMatched,
    )
    .unwrap();
    assert_eq!(json!(skipped), f["skipExpected"]);
}

fn assert_trace(report: &Value, simulation: &Value) {
    assert_eq!(report["path"], simulation["path"]);
    if simulation["kind"] == "skipped" {
        assert_eq!(report["status"], "skipped");
        assert_eq!(report["reason"], simulation["reason"]);
        assert!(report.get("operands").is_none());
    } else {
        assert_eq!(
            report["status"],
            if simulation["matched"] == true {
                "matched"
            } else {
                "notMatched"
            }
        );
        if simulation["kind"] == "group" {
            assert_eq!(report["rawMatched"], simulation["rawMatched"]);
            assert_eq!(report["shortCircuitAt"], simulation["shortCircuitAt"]);
            for (child, trace) in report["children"]
                .as_array()
                .unwrap()
                .iter()
                .zip(simulation["children"].as_array().unwrap())
            {
                assert_trace(child, trace);
            }
        }
    }
}

#[test]
fn reports_follow_every_simulation_fixture() {
    let f: Value = serde_json::from_str(include_str!("../../../fixtures/simulation.fixtures.json")).unwrap();
    for case in f["cases"].as_array().unwrap() {
        let result = report_condition(
            &case["condition"],
            &case["catalog"],
            case["record"].as_object().unwrap(),
            case["allowEmpty"] == true,
            None,
        )
        .unwrap();
        let result = json!(result);
        assert_eq!(result["matched"], case["expected"]["matched"]);
        assert_eq!(result["decisiveRules"], case["expected"]["decisiveRules"]);
        assert_trace(&result["trace"], &case["expected"]["trace"]);
    }
}

#[test]
fn operands_preserve_empty_values_and_unary_shape() {
    let f = fixture();
    for (field, value) in [
        ("title", json!(null)),
        ("title", json!("")),
        ("score", json!(0)),
        ("active", json!(false)),
    ] {
        let condition =
            json!({"combinator":"and","not":true,"rules":[{"field":field,"operator":"notNull","value":null}]});
        let row = json!({field:value});
        let report = json!(report_condition(&condition, &f["catalog"], row.as_object().unwrap(), false, None).unwrap());
        let operands = &report["trace"]["children"][0]["operands"];
        assert_eq!(operands["actual"], value);
        assert!(operands.get("actual").is_some());
        assert!(operands.get("expected").is_none());
    }
    let empty = json!({"combinator":"and","not":false,"rules":[]});
    assert_eq!(
        report_condition(&empty, &f["catalog"], &Default::default(), true, None)
            .unwrap()
            .matched,
        Some(true)
    );
}

#[test]
fn invalid_inputs_remain_errors_and_are_evidenced() {
    let f = fixture();
    for (condition, catalog, record) in [
        (f["condition"].clone(), f["catalog"].clone(), json!({})),
        (json!(null), f["catalog"].clone(), f["record"].clone()),
        (f["condition"].clone(), json!(null), f["record"].clone()),
    ] {
        let mut evidence = Vec::new();
        let row = record.as_object().unwrap();
        let error = report_condition(
            &condition,
            &catalog,
            row,
            false,
            Some(&mut |snapshot| evidence.push(snapshot.clone())),
        )
        .unwrap_err();
        assert_eq!(
            error,
            simulate_condition(&condition, &catalog, row, false, None).unwrap_err()
        );
        assert_eq!(evidence.len(), 1);
        assert_eq!(json!(evidence[0])["outcome"]["status"], "failed");
    }
    assert!(skip_condition(&Value::Null, &f["catalog"], false, ReportSkipReason::NotSelected).is_err());
    assert!(skip_condition(&f["condition"], &Value::Null, false, ReportSkipReason::UpstreamFailed).is_err());
}

#[test]
fn plugin_reports_share_correlation_outputs_and_failures() {
    let f: Value = serde_json::from_str(include_str!("../../../fixtures/plugin.json")).unwrap();
    let (plan, catalog, record) = (&f["plan"], &f["catalog"], &f["record"]);
    let start = report_plugin(plan, catalog, record, None, None).unwrap();
    assert_eq!(
        start["requestId"],
        evaluate_plugin(plan, catalog, record, None, None).unwrap()["requestId"]
    );
    assert_eq!(start["post"]["trace"]["reason"], "awaitingPlugin");
    for reply in [
        json!({"status":"ok","requestId":start["requestId"],"result":f["result"]}),
        json!({"status":"failed","requestId":start["requestId"],"error":"offline"}),
        json!({"status":"ok","requestId":"wrong","result":f["result"]}),
        json!({"status":"ok","requestId":start["requestId"],"result":{}}),
    ] {
        let mut evidence = Vec::new();
        let report = report_plugin(
            plan,
            catalog,
            record,
            Some(&reply),
            Some(&mut |s| evidence.push(s.clone())),
        );
        let normal = evaluate_plugin(plan, catalog, record, Some(&reply), None);
        match (report, normal) {
            (Ok(report), Ok(normal)) => {
                assert_eq!(report["matched"], normal["matched"]);
                assert_eq!(report["outputs"], normal["outputs"]);
                assert_trace(&report["post"]["trace"], &normal["post"]["trace"]);
            }
            (Err(report), Err(normal)) => assert_eq!(report, normal),
            pair => panic!("report and evaluation disagree: {pair:?}"),
        }
        assert_eq!(evidence.len(), 1);
        assert_eq!(json!(evidence[0])["input"]["operation"], "report");
    }
}

#[test]
fn plugin_reports_cover_skip_no_precondition_and_ai_absence() {
    let f: Value = serde_json::from_str(include_str!("../../../fixtures/plugin.json")).unwrap();
    let mut plan = f["plan"].clone();
    plan["precondition"]["not"] = json!(true);
    let report = report_plugin(&plan, &f["catalog"], &f["record"], None, None).unwrap();
    assert_eq!(report["status"], "skipped");
    assert_eq!(report["post"]["trace"]["reason"], "preconditionFailed");
    assert!(report["post"].get("matched").is_none());
    assert!(report_plugin(&plan, &f["catalog"], &f["record"], Some(&json!({})), None).is_err());
    plan["precondition"] = Value::Null;
    plan["plugin"] = json!("ai");
    let start = report_plugin(&plan, &f["catalog"], &f["record"], None, None).unwrap();
    assert!(start["pre"].is_null());
    let reply = json!({"status":"ok","requestId":start["requestId"],"result":"not json"});
    let report = report_plugin(&plan, &f["catalog"], &f["record"], Some(&reply), None).unwrap();
    assert_eq!(report["outputs"], json!({"text":"not json"}));
    assert_eq!(
        report["post"]["trace"]["children"][0]["operands"]["actual"],
        Value::Null
    );
}
