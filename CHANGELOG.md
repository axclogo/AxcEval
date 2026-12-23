# Changelog
All notable changes are documented here. This project follows Semantic Versioning.
## [Unreleased]

## [0.6.0] - 2026-12-23

- Add `report_condition`, `skip_condition` and `report_plugin` across Rust, Python and WebAssembly (`reportCondition`, `skipCondition`, `reportPlugin`). Reports include typed operands, recursive skipped trees, decisive rules and plugin pre/post phases, using the existing evaluator and structured errors. Closes #19.
- Export shared, discriminated report types from all npm runtime entries; `reportPlugin` accepts a three-argument first-phase call in TypeScript. Verify installed packages under NodeNext and Bundler resolution.

## [0.5.0] - 2026-12-22

- Add `condition_fields(condition, catalog, allow_empty)` and `plugin_fields(plan, catalog)` in Rust, Python and WebAssembly (`conditionFields`, `pluginFields`). They return the record fields evaluation requires, from the same definition the record checks use: depth-first first-reference order without duplicates, independent of short-circuiting. Plugin results cover both phases (precondition, inputs, postcondition) and exclude `plugin.*` outputs. Invalid input returns the same errors as `validate_condition` / `validate_plugin`. Protocol fixture: `fixtures/fields.fixtures.json`.

## [0.4.0] - 2026-12-02

- Add versioned external plugin decisions, typed JSONPath outputs, two-phase evaluation, traces and evidence in Rust, Python and WebAssembly.
- **Breaking:** remove the original AI decision API (`validate_decision`, `validate_decision_plan`, `evaluate_decision`, `DecisionResult`, `EvidenceKind::Decision`, Python `validate_decision` / `evaluate_decision`, WebAssembly `validateDecision` / `evaluateDecision`) and its fixtures. Use the plugin API (`validate_plugin`, `evaluate_plugin`, ...). The `decisionInvalid` error kind remains, now used only for plugin failures. Consumers on the 0.3.0 wheel (AxcRelayEngine) must migrate before upgrading.
- Add `containsAny` and `containsAll` to the built-in operators of `string` fields (after `in` / `notIn`, before `null` / `notNull`). They use the same word-list rules as array fields: a non-empty list of non-empty, unique strings, case-insensitive substring match, no match on a null or empty field value.
- Add `fixtures/operators.json`, the frozen list of built-in operators per data type (`{name, valueShape}`), as a public protocol. A Rust test fails when `operators_for` differs from it in content or order; update the file and this changelog together.
- Fix DuckDB SQL for `contains`, `beginsWith`, `endsWith`, `containsAny` and `containsAll`: the emitted `ESCAPE '\\'` was a two-character string that DuckDB rejects. It is now `ESCAPE '\'`, and escaped field-reference patterns use matching single-backslash literals. DuckDB `contains`, `containsAny` and `containsAll` on `array` and `typedArray` fields now also declare `ESCAPE '\'`; before, `%` and `_` in the search text were not escaped correctly and matched wrongly.
- npm `@axclogo/eval` 0.4.0 keeps the bundler entry `.` and adds subpaths `./web` (`wasm-pack --target web`; call `init()` or `initSync()` first), `./node` (CommonJS, loads the wasm synchronously; verified on Node 22) and `./operators.json` (the protocol file). `./web/axc_eval_wasm_bg.wasm` is also exported.



## [0.3.3] - 2026-11-26

- Read the release manifest from the packed archive and publish that local file through GitHub Actions. The 0.3.2 tag did not produce an npm release.
- Correct the bootstrap documentation to build and inspect the first npm archive from the reviewed release commit.

## [0.3.1] - 2026-11-26

- Publish the WebAssembly binding as `@axclogo/eval` after the originally planned npm scope was unavailable.
- Add a token-free npm Trusted Publisher release gate for the `@axclogo/eval` WebAssembly package.
- Publish npm-specific installation, runtime and package-contract documentation.

## [0.3.0] - 2026-11-25

- Add exact condition simulation traces for frontend record testing, including negation and short-circuit visibility.
- Add stable decisive-rule paths without adding node identifiers to persisted condition protocols.
- Expose simulation through Rust, Python, and WebAssembly using the same core execution engine as matching.
- Establish mandatory engineering principles covering single semantic paths, explicit contracts, visible errors, and
  clean source handoff.
- Avoid all evidence-input construction when the optional callback is absent.

## [0.2.0] - 2026-11-25

- Add optional evidence callbacks for condition and AI decision evaluations, including structured error attempts.
- Add deterministic evidence snapshot identifiers and repeat the model request ID in final decision results.
- Add simulated compliant, negative, schema-invalid, and malformed model-answer tests.
- Require an explicit runtime model allowlist and reject unsupported locales without substitution.
- Keep evidence optional on the primary evaluation APIs instead of exposing parallel entry points.
- Fail release metadata generation when the version tag is missing or malformed.

## [0.1.0] - 2026-11-25

- Add strict catalog, condition and decision validation with structured issues.
- Add deterministic in-memory condition and two-phase decision evaluation.
- Add ClickHouse and DuckDB boolean-expression compilation.
- Add Python 3.11 abi3 and WebAssembly bindings.
