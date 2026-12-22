# API reference

The Rust crate is the normative API. Python uses `snake_case`; WebAssembly uses the corresponding `camelCase` names.

## `validate_catalog(catalog)`

Returns a typed catalog or raises a catalog error. Catalog errors identify invalid configuration such as duplicate field
names, illegal option placement, unsupported operators, or invalid value sources.

## `validate_condition(condition, catalog, allow_empty)`

Returns all structured issues in stable traversal order. Invalid catalog configuration is returned separately.

## `matches(condition, catalog, record, allow_empty, evidence_callback)`

Validates the condition and referenced record values, then returns a boolean. Invalid conditions and record type errors
are distinct error variants. When `evidence_callback` is present, it receives exactly one snapshot for either success or
error. When absent, the evaluator does not construct a snapshot.

## `condition_fields(condition, catalog, allow_empty)`
Returns the names of the record fields that `matches` and `simulate_condition` require for the condition. Hosts can
fetch exactly these values before evaluation, and editors can show which fields a condition depends on.
- The list contains every rule `field` and, for `valueSource: "field"`, the referenced field. Record checks in
  `matches` and `simulate_condition` use the same definition, so a record that carries these keys never fails with a
  missing-field `recordType` error, and every listed field is required.
- Short-circuiting does not matter: a field is listed whenever the condition references it.
- Order is depth-first first reference; each name appears once. An empty root group accepted with `allow_empty` returns
  an empty list.
- Invalid catalogs return `catalog` errors and invalid conditions return `conditionInvalid` with the same issues as
  `validate_condition`. No partial list is returned.
The function takes no record and performs no I/O. WebAssembly exposes `conditionFields`.
## `simulate_condition(condition, catalog, record, allow_empty, evidence_callback)`

Uses the same validator, record checks, operators, and short-circuit engine as `matches`, then returns:

- `matched`: the root result.
- `trace`: a tree of `group`, `rule`, and `skipped` nodes addressed by protocol paths.
- `decisiveRules`: evaluated leaf rules that produced the actual root result.

Group traces contain `rawMatched`, the result before `not`; `matched`, the result after `not`; and optional
`shortCircuitAt`, the child index that stopped evaluation. Skipped nodes report `andShortCircuit` or `orShortCircuit`.
A decisive rule may be matched when it contributes through a negated group. Traces do not duplicate record values; the
host already owns the selected record and can resolve each rule by path.

Python exposes `simulate_condition`; WebAssembly exposes `simulateCondition`. Invalid conditions and records return the
same structured errors as `matches`. The optional evidence callback follows the same contract as other evaluators.

## Evidence snapshots

Snapshots serialize as `{snapshotId, kind, input, outcome}`. `kind` is `condition` or `plugin`. `outcome` is either
`{status: "succeeded", result}` or `{status: "failed", error}`. The snapshot ID is a SHA-256 digest of canonical JSON
for the other fields. Snapshots deliberately omit timestamps, actors, storage identifiers, and retention policy; hosts
add those when persisting. Because inputs may contain sensitive data, hosts also own redaction and access control.

The Python and WebAssembly bindings expose the callback as the optional final argument of `matches`,
`simulateCondition`/`simulate_condition`, and `evaluatePlugin`/`evaluate_plugin`. Python exceptions and JavaScript
throws from a callback are propagated to the caller; the evaluation has already completed when the callback runs.

## `compile_sql(condition, catalog, dialect, columns, allow_empty)`

Returns `{sql, params}`. `dialect` is `clickhouse` or `duckdb`. `columns` maps field names to
`{expression, column_type}`.

## `operators_for(field)`

Returns the executable operators for one field. An explicit field operator list is returned after catalog validation;
otherwise the built-in list is selected by data type. The built-in lists are frozen in
[`fixtures/operators.json`](../fixtures/operators.json), published in npm as `@axclogo/eval/operators.json`; a test
requires `operators_for` to match it exactly.

## Errors

Errors serialize with a `kind` discriminator:

- `catalog`
- `conditionInvalid` with `issues`
- `decisionInvalid` with `issues`
- `recordType` with `field` and `expected`
- `sql` with `message`

## Plugin decisions (version 1)

`validate_plugin(plan, catalog)` validates a plan, including its optional precondition and required nonempty
postcondition. All plugin entry points reject invalid input with structured errors; they never execute plugin code or
perform I/O. Python names use snake_case and WebAssembly names use camelCase.

```json
{
  "version": 1,
  "plugin": "http",
  "config": {},
  "inputs": {"item": "id"},
  "outputs": [{"key": "score", "path": "$.items[0].score", "type": "number"}],
  "precondition": null,
  "postcondition": {
    "combinator": "and", "not": false,
    "rules": [{"field": "plugin.score", "operator": ">=", "valueSource": "field", "value": "minimum"}]
  }
}
```

The original catalog defines `id` and `minimum`; output fields are derived from `outputs`. Catalog field names starting
with `plugin.` are reserved. Config is an opaque JSON object owned and validated by the selected plugin. Enabling a
plugin in an editor does not supply a runtime implementation; callers register one explicitly. Plugin identifiers are
nonempty strings. `ai` has the response-text behavior below; other identifiers use the ordinary JSON result protocol.

### Input selection and testing

`plugin_input(bindings, catalog, record)` / `pluginInput` selects the mapped original fields and validates their declared
types. Parameter names must be ASCII identifiers and source fields must exist and be enabled. No field-name path lookup
or coercion occurs. This function can be used for a plugin test before output mappings and postconditions are authored.

`project_plugin_outputs(plugin, outputs, result)` / `projectPluginOutputs` previews exactly the same mapping used during
evaluation. Output keys must be unique ASCII identifiers. Supported scalar types are `string`, `number`, and `boolean`.
Paths support root `$`, ASCII identifier keys after a dot, and canonical nonnegative array indices (`[0]`, `[12]`). Each
path selects exactly one value. Wildcards, filters, quoted keys, negative indices and leading-zero indices are rejected.
Missing paths, null values and incorrect types are errors. Empty strings, zero and false retain their original values.

### Required fields
`plugin_fields(plan, catalog)` / `pluginFields` returns the original record fields the host must supply to
`evaluate_plugin`. Both phases must receive the same record, because the request ID covers it, so the list covers
both phases: precondition fields (as in `condition_fields`), then input source fields in parameter-name order, then
postcondition fields. Each name appears once. `plugin.<key>` and `plugin.text` are supplied by the engine and are never
listed. A precondition that skips the plugin at runtime does not shorten the list. Invalid plans and catalogs return the
same errors as `validate_plugin`.
### Evaluation

`evaluate_plugin(plan, catalog, record, reply?, evidence_callback?)` / `evaluatePlugin` returns one of:

- `{status: "skipped", pre}` when the precondition fails. A reply for a skipped evaluation is an error.
- `{status: "needPlugin", requestId, input, pre}` when an invocation is needed.
- `{status: "decided", requestId, matched, outputs, pre, post}` after a valid reply and postcondition evaluation.

`pre` is null when no precondition is configured; other gate values are ordinary simulation results. Invoke the selected
plugin externally with `input` and its `config`, then return `{status: "ok", requestId, result}` or
`{status: "failed", requestId, error}`. Failed execution is a structured error, never a negative match. The reply ID must
match the SHA-256 identity of the canonical plan, catalog and record. Identical inputs have identical IDs: hosts must
also correlate each invocation independently, including concurrent identical inputs. The core is stateless and does not
provide replay prevention or cancellation.

Postconditions read original fields and `plugin.<key>` from the same record. A comparison against an original field
uses the standard `valueSource: "field"` contract. The final `matched` value is the postcondition result. Evidence gets
exactly one snapshot of each evaluation attempt, including its raw reply and errors; hosts control retention/redaction.

### AI responses

The `ai` result must be original text. `plugin.text` is always available and `text` is a reserved output key. A complete
JSON parse is attempted without extracting Markdown fences or guessing JSON fragments. If parsing fails, mapped JSON
outputs are absent in `outputs` and have the condition engine's null/empty semantics for postconditions. This permits
keyword matching on the original text. If parsing succeeds, every declared output mapping must be present and correctly
typed. Malformed JSON is permitted text; a valid JSON response that violates mappings is an error.

### Stable plugin issue codes

Plugin failures use `decisionInvalid` with `{code, path, params}` issues. `params.detail` describes the failure. In
addition to condition codes, plugin validation uses `type`, `option`, and `outputName`, plus:

| Code | Meaning |
| --- | --- |
| `inputField` | Invalid input parameter identifier, unknown source field, or disabled source field |
| `reservedField` | Original catalog contains a field in the reserved `plugin.` namespace |
| `jsonPath` | Output path is outside the supported single-value syntax |
| `missingOutput` | A declared output path has no value |
| `requestMismatch` | Reply belongs to different inputs or arrives for a skipped precondition |
| `pluginFailed` | Caller reported failed execution; `params.detail` retains the error JSON |

See `fixtures/plugin.json` and `fixtures/plugin-errors.json` for executable examples. Catalog errors and source-record
type errors retain their existing distinct error variants.
