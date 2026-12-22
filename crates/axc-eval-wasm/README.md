# @axclogo/eval

Deterministic WebAssembly evaluator for typed condition trees and externally executed plugin decision plans. The package performs no
network, database, filesystem, clock, or model I/O. Applications provide catalogs, records and model answers explicitly.

This is AxcEval's official npm distribution. It is an optional package and is not a transitive
dependency of `@axclogo/uikit`. Applications using the UIKit condition simulator install this package explicitly and pass
its `simulateCondition` export through the component's `simulate` prop.

## Install

```sh
npm install @axclogo/eval
```

| Import                         | Use                                                                          |
| ------------------------------ | ---------------------------------------------------------------------------- |
| `@axclogo/eval`                | ESM for bundlers with WebAssembly module support; no initialization call     |
| `@axclogo/eval/web`            | ESM without a bundler; `await init()` once, or `initSync()` with the bytes   |
| `@axclogo/eval/node`           | CommonJS for Node 22+; loads the wasm synchronously, no initialization call  |
| `@axclogo/eval/operators.json` | Built-in operator protocol: `{ "<dataType>": [{ "name", "valueShape" }] }`   |
### Browser without a bundler
```js
import init, { matches } from "/node_modules/@axclogo/eval/web/axc_eval_wasm.js";
await init(); // fetches axc_eval_wasm_bg.wasm next to the module
```
### Node
The root entry imports `.wasm` as an ES module and needs a bundler. In Node use `./node`:
```js
const api = require("@axclogo/eval/node"); // or: import api from "@axclogo/eval/node"
api.matches(condition, catalog, record, false);
```
`./web` also works in Node when you read the file yourself:
```js
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { initSync, matches } from "@axclogo/eval/web";
const wasm = createRequire(import.meta.url).resolve("@axclogo/eval/web/axc_eval_wasm_bg.wasm");
initSync({ module: await readFile(wasm) });
```
### Operator protocol
```js
import operators from "@axclogo/eval/operators.json" with { type: "json" };
```
Keys are `string`, `number`, `date`, `datetime`, `boolean`, `enum`, `array` (no `values`), `arrayWithValues`, `typedArray`
and `object`. Each value is the ordered operator list `operatorsFor` returns for a field of that kind with no explicit
`operators`. The file is a public protocol; changes are listed in the changelog.

## Condition simulation

```ts
import { simulateCondition } from "@axclogo/eval";

const catalog = {
  fields: [{ name: "score", label: "Score", dataType: "number" }],
};
const condition = {
  combinator: "and",
  not: false,
  rules: [{ field: "score", operator: ">=", value: 80 }],
};

const result = simulateCondition(condition, catalog, { score: 92 }, false);
console.log(result.matched); // true
```

Exports include `validateCatalog`, `validateCondition`, `conditionFields`, `matches`, `simulateCondition`,
`validatePlugin`, `pluginFields`, `pluginInput`, `projectPluginOutputs`, `evaluatePlugin`, `compileSql` and
`operatorsFor`. Inputs and outputs are plain JavaScript values. Invalid data throws
structured errors; the evaluator does not coerce values or turn errors into negative matches.

See the [repository README](https://github.com/axclogo/AxcEval#readme),
[API reference](https://github.com/axclogo/AxcEval/blob/main/docs/API.md) and
[execution semantics](https://github.com/axclogo/AxcEval/blob/main/docs/SEMANTICS.md).

Licensed under Apache-2.0.
