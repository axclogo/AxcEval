# AxcEval

[![CI](https://github.com/axclogo/AxcEval/actions/workflows/ci.yml/badge.svg)](https://github.com/axclogo/AxcEval/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

AxcEval is a pure, deterministic evaluator for typed condition trees and externally executed plugin decision plans. The Rust core
validates and evaluates JSON protocols and compiles conditions to ClickHouse or DuckDB boolean expressions. Python and
WebAssembly bindings expose the same behavior without duplicating the rules.

The library performs no network, database, filesystem, clock, or model I/O. Applications supply records, model answers,
and SQL column expressions explicitly.

## Features

- Strict field catalogs and structured validation issues (`{code, path, params}`)
- Nested `and` / `or` / `not` groups with scalar, list, range, array and typed-array operators
- Strict record typing with no coercion or implicit path lookup
- Required-field queries for conditions and plugin plans, so hosts fetch only the values evaluation needs
- Plugin decisions: precondition, externally executed plugin, typed output projection, postcondition
- Optional evidence callbacks for successful and failed condition or plugin attempts
- Exact condition simulation traces with decisive rules and short-circuit visibility
- Parameterized ClickHouse output and escaped DuckDB output
- Rust, Python 3.11+ abi3, and WebAssembly targets

## Distributions

| Runtime                 | Distribution                        | Status                                                |
| ----------------------- | ----------------------------------- | ----------------------------------------------------- |
| JavaScript / TypeScript | `npm install @axclogo/eval`         | Official WebAssembly package: bundler, plain browser and Node entries |
| Python 3.11+            | Versioned wheels on GitHub Releases | Native abi3 binding; not published to PyPI            |
| Rust                    | Workspace source in this repository | Normative core; not published to crates.io            |

The npm package is optional and independent of `@axclogo/uikit`. UIKit does not bundle Eval or WASM; applications that use
the condition simulator explicitly pass Eval's `simulateCondition` export to the component.

## Rust

```rust
use axc_eval::matches;
use serde_json::json;

let catalog = json!({"fields": [{"name": "score", "label": "Score", "dataType": "number"}]});
let condition = json!({
    "combinator": "and",
    "not": false,
    "rules": [{"field": "score", "operator": ">=", "value": 80}]
});
let record = json!({"score": 92}).as_object().unwrap().clone();

assert!(matches(&condition, &catalog, &record, false, None)?);
# Ok::<(), axc_eval::AxcError>(())
```

## Python

Release wheels expose ordinary Python dictionaries and lists:

```python
import axc_eval

catalog = {"fields": [{"name": "score", "label": "Score", "dataType": "number"}]}
condition = {
    "combinator": "and",
    "not": False,
    "rules": [{"field": "score", "operator": ">=", "value": 80}],
}

assert axc_eval.matches(condition, catalog, {"score": 92})
```

Evidence is opt-in. The callback receives a serializable snapshot that the host may persist or discard:

```python
snapshots = []
matched = axc_eval.matches(condition, catalog, {"score": 92}, evidence_callback=snapshots.append)
```

Frontends can simulate the same execution path and map trace paths back to their condition editor:

```python
simulation = axc_eval.simulate_condition(condition, catalog, {"score": 92})
assert simulation["matched"] is True
```

## WebAssembly

Install the official JavaScript/WebAssembly package from npm:

```sh
npm install @axclogo/eval
```

```ts
import { simulateCondition } from "@axclogo/eval";

const result = simulateCondition(condition, catalog, record, false);
```

The package has four entries:
| Import                          | Use                                                                                   |
| ------------------------------- | ------------------------------------------------------------------------------------- |
| `@axclogo/eval`                 | ESM for bundlers with WebAssembly module support; no initialization call              |
| `@axclogo/eval/web`             | ESM without a bundler; call `await init()` once (browser) before using the functions  |
| `@axclogo/eval/node`            | CommonJS for Node 22+; loads the wasm synchronously, no initialization call           |
| `@axclogo/eval/operators.json`  | The built-in operator protocol (see below)                                            |
Plain browser, no bundler (for example from `node_modules/@axclogo/eval/web/`):
```js
import init, { matches } from "/node_modules/@axclogo/eval/web/axc_eval_wasm.js";
await init(); // fetches axc_eval_wasm_bg.wasm next to the module
```
Node (the root entry needs a bundler; use `./node`, or `./web` with `initSync`):
```js
import api from "@axclogo/eval/node"; // or: const api = require("@axclogo/eval/node");
api.matches(condition, catalog, record, false);
```
```js
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { initSync, matches } from "@axclogo/eval/web";
const wasm = createRequire(import.meta.url).resolve("@axclogo/eval/web/axc_eval_wasm_bg.wasm");
initSync({ module: await readFile(wasm) });
```
The package exports `validateCatalog`, `validateCondition`, `conditionFields`, `matches`,
`simulateCondition`, `validatePlugin`, `pluginFields`, `pluginInput`, `projectPluginOutputs`,
`evaluatePlugin`, `compileSql`, and `operatorsFor`. Inputs and outputs are
plain JavaScript values. The npm package is not required by Rust or Python consumers.

## Built-in operators
`fixtures/operators.json` is the **public protocol** for the built-in operator list and is published as
`@axclogo/eval/operators.json`. It maps a data-type key to the ordered `{name, valueShape}` list that `operators_for`
returns for a field with no explicit `operators`. Keys: `string`, `number`, `date`, `datetime`, `boolean`, `enum`,
`array` (no `values`), `arrayWithValues` (array with `values`), `typedArray`, `object`. UIKit and other clients compare
their own lists against it. A Rust test fails if the code and the file differ in content or order.
`valueShape` is `none`, `scalar`, `list` or `range`. Every list ends with `null`, `notNull`.
| Data type                      | Operators (before `null`, `notNull`)                                                               |
| ------------------------------ | -------------------------------------------------------------------------------------------------- |
| `string`                       | `=` `!=` `contains` `doesNotContain` `beginsWith` `endsWith` `regex` `notRegex` `in` `notIn` `containsAny` `containsAll` |
| `number`                       | `=` `!=` `>` `>=` `<` `<=` `between` `notBetween` `isZero` `isNotZero`                             |
| `date`, `datetime`             | `=` `!=` `>` `>=` `<` `<=` `between` `notBetween`                                                  |
| `boolean`                      | `=` `!=`                                                                                           |
| `enum`                         | `=` `!=` `in` `notIn`                                                                              |
| `array` without `values`       | `contains` `doesNotContain` `containsAny` `containsAll`                                            |
| `array` with `values`          | `hasAny` `hasAll` `hasNone`                                                                        |
| `typedArray`                   | `hasAny` `hasAll` `hasNone` `contains` `doesNotContain` `containsAny` `containsAll`                |
| `object`                       | none                                                                                               |
`containsAny` / `containsAll` take a non-empty list of unique, non-empty strings and match substrings, ignoring case.
## Plugin decisions

Plugin plans combine an optional precondition, an externally executed plugin, and a required postcondition. AI, model,
JavaScript, HTTP, script, and custom implementations all use the same protocol. Eval performs no plugin execution: the
caller handles the `needPlugin` request and returns an explicitly correlated result. Output mappings expose typed JSON
values beside original record fields. AI additionally exposes its original response text.

Use `validatePlugin`, `pluginInput`, `projectPluginOutputs`, and `evaluatePlugin` in JavaScript, or the equivalent
snake_case functions in Python. See the [complete contract](docs/API.md#plugin-decisions-version-1) and
[shared example](fixtures/plugin.json). Evidence callbacks capture successful and failed plugin attempts.

## Protocol and API

See [execution semantics](docs/SEMANTICS.md), the [API reference](docs/API.md), and the mandatory
[engineering principles](docs/ENGINEERING.md). Validation issue codes and protocol fixtures are versioned under
`fixtures/` so integrations can verify protocol stability.

## Development

Rust 1.85 or newer is required.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo llvm-cov -p axc-eval --all-targets --fail-under-lines 98
cargo build --release --target wasm32-unknown-unknown -p axc-eval-wasm
```

CI also builds the Python 3.11 binding with `uv` and executes both binding smoke scripts against the shared simulation
fixtures.

Read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting changes. Security reports follow [SECURITY.md](SECURITY.md).
Release maintainers follow [docs/RELEASING.md](docs/RELEASING.md).

Licensed under [Apache License 2.0](LICENSE).
