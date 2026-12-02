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


def main() -> None:
	"""Run every binding check"""
	check_simulation()
	check_plugin()
	check_string_contains_and_operators()


if __name__ == "__main__":
	main()
