'use strict';

const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');

const root = resolve(__dirname, '..');
const modulePath = process.argv[2];
if (!modulePath) {
	throw new Error('usage: node scripts/smoke-wasm.cjs <generated-node-module>');
}

const api = require(resolve(modulePath));
const fixture = JSON.parse(readFileSync(resolve(root, 'fixtures/simulation.fixtures.json'), 'utf8'));

for (const testCase of fixture.cases) {
	const actual = api.simulateCondition(
		testCase.condition,
		testCase.catalog,
		testCase.record,
		testCase.allowEmpty,
	);
	if (JSON.stringify(actual) !== JSON.stringify(testCase.expected)) {
		throw new Error(`simulation output differs for ${testCase.name}`);
	}
	const matched = api.matches(
		testCase.condition,
		testCase.catalog,
		testCase.record,
		testCase.allowEmpty,
	);
	if (matched !== testCase.expected.matched) {
		throw new Error(`match result differs for ${testCase.name}`);
	}
}

const evidence = [];
const first = fixture.cases[0];
api.simulateCondition(first.condition, first.catalog, first.record, first.allowEmpty, (snapshot) => {
	evidence.push(snapshot);
});
if (evidence.length !== 1 || evidence[0].input.operation !== 'simulate') {
	throw new Error('simulation must emit exactly one explicit evidence snapshot');
}

console.log(`WebAssembly binding: ${fixture.cases.length} simulation fixtures passed`);

const assert = require('node:assert/strict');
const plugin = JSON.parse(readFileSync(resolve(root, 'fixtures/plugin.json'), 'utf8'));
api.validatePlugin(plugin.plan, plugin.catalog);
const request = api.evaluatePlugin(plugin.plan, plugin.catalog, plugin.record);
assert.deepEqual(request.input, api.pluginInput(plugin.plan.inputs, plugin.catalog, plugin.record));
const snapshots = [];
const reply = { status: 'ok', requestId: request.requestId, result: plugin.result };
const result = api.evaluatePlugin(plugin.plan, plugin.catalog, plugin.record, reply, (snapshot) => snapshots.push(snapshot));
assert.equal(result.matched, true);
assert.deepEqual(result.outputs, { score: 86 });
assert.deepEqual(api.projectPluginOutputs('http', plugin.plan.outputs, plugin.result), result.outputs);
assert.equal(snapshots.length, 1);
assert.equal(snapshots[0].kind, 'plugin');
assert.throws(() => api.evaluatePlugin(plugin.plan, plugin.catalog, plugin.record,
    { status: 'failed', requestId: request.requestId, error: 'offline' }),
    (error) => error.issues[0].code === 'pluginFailed');
assert.throws(() => api.evaluatePlugin(plugin.plan, plugin.catalog, plugin.record, undefined,
    () => { throw new Error('evidence failure'); }), /evidence failure/);
console.log('WebAssembly binding: plugin input, projection, evaluation, errors and evidence passed');
const stringCatalog = { fields: [{ name: 'text', label: 'Text', dataType: 'string' }] };
const containsAny = {
	combinator: 'and',
	not: false,
	rules: [{ field: 'text', operator: 'containsAny', value: ['zzz', 'WORLD'] }],
};
assert.equal(api.matches(containsAny, stringCatalog, { text: 'Hello world' }, false), true);
assert.equal(api.matches(containsAny, stringCatalog, { text: null }, false), false);
const operatorFixture = JSON.parse(readFileSync(resolve(root, 'fixtures/operators.json'), 'utf8'));
const toProtocol = (operators) => operators.map(({ name, valueShape }) => ({ name, valueShape }));
assert.deepEqual(toProtocol(api.operatorsFor(stringCatalog.fields[0])), operatorFixture.string);
console.log('WebAssembly binding: string containsAny and operators.json passed');

const fields = JSON.parse(readFileSync(resolve(root, 'fixtures/fields.fixtures.json'), 'utf8'));
const fieldsOrError = (call) => {
	try {
		return { fields: call() };
	} catch (error) {
		return { error };
	}
};
const expectedFields = (testCase) => ('fields' in testCase ? { fields: testCase.fields } : { error: testCase.error });
const pick = (names) => Object.fromEntries(names.map((name) => [name, fields.record[name]]));
for (const testCase of fields.conditions) {
	const actual = fieldsOrError(() => api.conditionFields(testCase.condition, fields.catalog, testCase.allowEmpty));
	assert.deepEqual(actual, expectedFields(testCase), testCase.name);
	if (actual.fields) {
		api.matches(testCase.condition, fields.catalog, pick(actual.fields), testCase.allowEmpty);
	}
}
for (const testCase of fields.plugins) {
	const actual = fieldsOrError(() => api.pluginFields(testCase.plan, fields.catalog));
	assert.deepEqual(actual, expectedFields(testCase), testCase.name);
	if (actual.fields) {
		const row = pick(actual.fields);
		const start = api.evaluatePlugin(testCase.plan, fields.catalog, row);
		const reply = { status: 'ok', requestId: start.requestId, result: testCase.result };
		assert.equal(api.evaluatePlugin(testCase.plan, fields.catalog, row, reply).status, 'decided', testCase.name);
	}
}
console.log(`WebAssembly binding: ${fields.conditions.length + fields.plugins.length} field fixtures passed`);

const reportFixture = JSON.parse(readFileSync(resolve(root, 'fixtures/report.fixtures.json'), 'utf8'));
const reportArgs = [reportFixture.condition, reportFixture.catalog, reportFixture.record, false];
const reportSnapshots = [];
assert.deepEqual(api.reportCondition(...reportArgs, (s) => reportSnapshots.push(s)), reportFixture.expected);
assert.equal(reportSnapshots.length, 1);
assert.deepEqual(reportSnapshots[0].outcome.result, reportFixture.expected);
assert.deepEqual(api.skipCondition(reportFixture.condition, reportFixture.catalog, 'earlierBranchMatched', false),
	reportFixture.skipExpected);
const pluginReport = api.reportPlugin(plugin.plan, plugin.catalog, plugin.record);
assert.equal(pluginReport.requestId, request.requestId);
assert.equal(pluginReport.post.trace.reason, 'awaitingPlugin');
const completedReport = api.reportPlugin(plugin.plan, plugin.catalog, plugin.record, reply);
assert.equal(completedReport.matched, true);
assert.equal(completedReport.post.schemaVersion, 1);
assert.throws(() => api.reportCondition(...reportArgs, () => { throw new Error('callback failed'); }), /callback failed/);
assert.throws(() => api.reportPlugin(plugin.plan, plugin.catalog, plugin.record, undefined,
	() => { throw new Error('callback failed'); }), /callback failed/);
assert.throws(() => api.skipCondition(reportFixture.condition, reportFixture.catalog, 'invalid', false));
assert.throws(() => api.reportCondition(reportFixture.condition, reportFixture.catalog, {}, false),
	(error) => error.kind === 'recordType');
console.log('WebAssembly binding: reports, recursive skips, plugin phases and callbacks passed');
