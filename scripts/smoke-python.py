"""Exercise the installed Python binding against the shared fixtures. 用共享 fixture 验证已安装的 Python 绑定。"""
from __future__ import annotations

import json
from pathlib import Path

import axc_eval

ROOT = Path(__file__).resolve().parent.parent


def load(name: str) -> dict:
	"""Read one JSON fixture"""
	return json.loads((ROOT / "fixtures" / name).read_text(encoding="utf-8"))


def check_simulation() -> None:
	"""Simulation and matching agree with the fixtures, and evidence is emitted once"""
	cases = load("simulation.fixtures.json")["cases"]
	for case in cases:
		args = (case["condition"], case["catalog"], case["record"], case["allowEmpty"])
		if axc_eval.simulate_condition(*args) != case["expected"]:
			raise AssertionError(f"simulation output differs for {case['name']}")
		if axc_eval.matches(*args) != case["expected"]["matched"]:
			raise AssertionError(f"match result differs for {case['name']}")
	first = cases[0]
	first_args = (first["condition"], first["catalog"], first["record"], first["allowEmpty"])
	evidence: list[dict[str, object]] = []
	axc_eval.simulate_condition(*first_args, evidence.append)
	if len(evidence) != 1 or evidence[0]["input"]["operation"] != "simulate":
		raise AssertionError("simulation must emit exactly one explicit evidence snapshot")
	print(f"Python binding: {len(cases)} simulation fixtures passed")


def check_plugin() -> None:
	"""Plugin input, projection, evaluation, failures and evidence callbacks"""
	plugin = load("plugin.json")
	args = (plugin["plan"], plugin["catalog"], plugin["record"])
	axc_eval.validate_plugin(*args[:2])
	request = axc_eval.evaluate_plugin(*args)
	assert request["input"] == axc_eval.plugin_input(plugin["plan"]["inputs"], *args[1:])
	snapshots = []
	reply = {"requestId": request["requestId"], "status": "ok", "result": plugin["result"]}
	result = axc_eval.evaluate_plugin(*args, reply, snapshots.append)
	assert result["matched"] and result["outputs"] == {"score": 86}
	assert axc_eval.project_plugin_outputs("http", plugin["plan"]["outputs"], plugin["result"]) == result["outputs"]
	assert len(snapshots) == 1 and snapshots[0]["kind"] == "plugin"
	try:
		axc_eval.evaluate_plugin(*args, {"requestId": request["requestId"], "status": "failed", "error": "offline"})
	except ValueError as error:
		assert json.loads(str(error))["issues"][0]["code"] == "pluginFailed"
	else:
		raise AssertionError("plugin failures must propagate")

	def reject_evidence(snapshot):
		raise RuntimeError("evidence failure")

	try:
		axc_eval.evaluate_plugin(*args, evidence_callback=reject_evidence)
	except RuntimeError as error:
		assert str(error) == "evidence failure"
	else:
		raise AssertionError("evidence failures must propagate")
	print("Python binding: plugin input, projection, evaluation, errors and evidence passed")


def check_string_contains_and_operators() -> None:
	"""String containsAny and the frozen operators.json protocol"""
	field = {"name": "text", "label": "Text", "dataType": "string"}
	rule = {"field": "text", "operator": "containsAny", "value": ["zzz", "WORLD"]}
	condition = {"combinator": "and", "not": False, "rules": [rule]}
	assert axc_eval.matches(condition, {"fields": [field]}, {"text": "Hello world"}) is True
	assert axc_eval.matches(condition, {"fields": [field]}, {"text": None}) is False
	listed = [{"name": item["name"], "valueShape": item["valueShape"]} for item in axc_eval.operators_for(field)]
	assert listed == load("operators.json")["string"]
	print("Python binding: string containsAny and operators.json passed")


def _fields_or_error(call, *args) -> dict:
	"""Run a field query, returning fields or the structured error. 执行字段查询，返回字段或结构化错误。"""
	try:
		return {"fields": call(*args)}
	except ValueError as error:
		return {"error": json.loads(str(error))}

def _expected(case: dict) -> dict:
	"""The fixture's expected fields or error. fixture 期望的字段或错误。"""
	return {key: case[key] for key in ("fields", "error") if key in case}

def check_fields() -> None:
	"""Field queries match fixtures and suffice for evaluation. 字段查询与 fixture 一致且足以求值。"""
	fixture = load("fields.fixtures.json")
	catalog, record = fixture["catalog"], fixture["record"]
	for case in fixture["conditions"]:
		actual = _fields_or_error(axc_eval.condition_fields, case["condition"], catalog, case["allowEmpty"])
		if actual != _expected(case):
			raise AssertionError(f"condition fields differ for {case['name']}")
		if "fields" in case:
			row = {name: record[name] for name in case["fields"]}
			axc_eval.matches(case["condition"], catalog, row, case["allowEmpty"])
	for case in fixture["plugins"]:
		actual = _fields_or_error(axc_eval.plugin_fields, case["plan"], catalog)
		if actual != _expected(case):
			raise AssertionError(f"plugin fields differ for {case['name']}")
		if "fields" in case:
			row = {name: record[name] for name in case["fields"]}
			start = axc_eval.evaluate_plugin(case["plan"], catalog, row)
			reply = {"status": "ok", "requestId": start["requestId"], "result": case["result"]}
			assert axc_eval.evaluate_plugin(case["plan"], catalog, row, reply)["status"] == "decided"
	print(f"Python binding: {len(fixture['conditions']) + len(fixture['plugins'])} field fixtures passed")

def check_reports() -> None:
	"""Reports share the frozen protocol and propagate callback errors. 报告遵循冻结协议并传播回调错误。"""
	f = load("report.fixtures.json")
	args = (f["condition"], f["catalog"], f["record"], False)
	snapshots = []
	assert axc_eval.report_condition(*args, snapshots.append) == f["expected"]
	assert len(snapshots) == 1 and snapshots[0]["outcome"]["result"] == f["expected"]
	assert axc_eval.skip_condition(*args[:2], "earlierBranchMatched") == f["skipExpected"]
	p = load("plugin.json")
	plugin_args = (p["plan"], p["catalog"], p["record"])
	start = axc_eval.report_plugin(*plugin_args)
	assert start["post"]["trace"]["reason"] == "awaitingPlugin"
	reply = {"status": "ok", "requestId": start["requestId"], "result": p["result"]}
	result = axc_eval.report_plugin(*plugin_args, reply)
	assert result["matched"] and result["post"]["schemaVersion"] == 1
	def reject(snapshot):
		raise RuntimeError("report callback failure")
	for call, params in [(axc_eval.report_condition, args), (axc_eval.report_plugin, plugin_args)]:
		try:
			call(*params, evidence_callback=reject)
		except RuntimeError as error:
			assert str(error) == "report callback failure"
		else:
			raise AssertionError("callback errors must propagate")
	for call, params in [
		(axc_eval.skip_condition, (*args[:2], "invalid")),
		(axc_eval.report_condition, (*args[:2], {}, False)),
	]:
		try:
			call(*params)
		except ValueError:
			pass
		else:
			raise AssertionError("invalid report inputs must fail")
	print("Python binding: reports, recursive skips, plugin phases and callbacks passed")

def main() -> None:
	"""Run every binding check"""
	check_simulation()
	check_plugin()
	check_string_contains_and_operators()
	check_fields()
	check_reports()


if __name__ == "__main__":
	main()
