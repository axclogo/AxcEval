// Installs the packed @axclogo/eval archive into a clean project and exercises every public entry
// under the current Node runtime: ".", "./node", "./web" (initSync) and "./operators.json".
//   node scripts/smoke-npm-package.mjs dist/axclogo-eval-<version>.tgz
// 把打好的 @axclogo/eval 压缩包装进干净项目，在当前 Node 下验证全部公开入口：
// "."、"./node"、"./web"（initSync）与 "./operators.json"。
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const archive = resolve(process.argv[2] ?? "");
if (!process.argv[2]) throw new Error("usage: node scripts/smoke-npm-package.mjs <archive.tgz>");
const root = resolve(import.meta.dirname, "..");
const directory = mkdtempSync(join(tmpdir(), "axc-eval-npm-"));
const run = (file) =>
  execFileSync(process.execPath, [file], { cwd: directory, stdio: "inherit" });
try {
  writeFileSync(join(directory, "package.json"), '{"private":true,"type":"module"}\n');
  execFileSync("npm", ["install", "--no-audit", "--no-fund", archive], { cwd: directory, stdio: "inherit" });
  writeFileSync(join(directory, "operators.expected.json"), readFileSync(join(root, "fixtures/operators.json")));
  const shared = `
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
export const catalog = { fields: [{ name: "text", label: "Text", dataType: "string" }] };
export const condition = { combinator: "and", not: false,
  rules: [{ field: "text", operator: "containsAny", value: ["zzz", "WORLD"] }] };
export function check(api) {
  assert.equal(api.matches(condition, catalog, { text: "Hello world" }, false), true);
  assert.equal(api.matches(condition, catalog, { text: null }, false), false);
  assert.equal(api.simulateCondition(condition, catalog, { text: "x" }, false).matched, false);
  const report = api.reportCondition(condition, catalog, { text: "Hello world" }, false);
  assert.equal(report.schemaVersion, 1);
  assert.equal(report.trace.children[0].operands.actual, "Hello world");
  const skipped = api.skipCondition(condition, catalog, "earlierBranchMatched", false);
  assert.equal(skipped.trace.children[0].status, "skipped");
  assert.equal(Object.hasOwn(skipped.trace.children[0], "operands"), false);
  assert.equal(typeof api.reportPlugin, "function");
}
export const expected = JSON.parse(readFileSync("operators.expected.json", "utf8"));
`;
  writeFileSync(join(directory, "shared.mjs"), shared);
  writeFileSync(
    join(directory, "node-cjs.cjs"),
    `const api = require("@axclogo/eval/node");
import("./shared.mjs").then(({ check }) => { check(api); console.log("npm ./node (require): ok"); });
`,
  );
  writeFileSync(
    join(directory, "node-esm.mjs"),
    `import api from "@axclogo/eval/node";
import { check } from "./shared.mjs";
check(api);
console.log("npm ./node (import): ok");
`,
  );
  writeFileSync(
    join(directory, "web-node.mjs"),
    `import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { initSync } from "@axclogo/eval/web";
import * as api from "@axclogo/eval/web";
import { check } from "./shared.mjs";
const require = createRequire(import.meta.url);
const wasm = join(dirname(require.resolve("@axclogo/eval/package.json")), "web", "axc_eval_wasm_bg.wasm");
initSync({ module: await readFile(wasm) });
check(api);
console.log("npm ./web (initSync + readFile): ok");
`,
  );
  writeFileSync(
    join(directory, "operators.mjs"),
    `import assert from "node:assert/strict";
import operators from "@axclogo/eval/operators.json" with { type: "json" };
import api from "@axclogo/eval/node";
import { expected } from "./shared.mjs";
assert.deepEqual(operators, expected);
assert.deepEqual(Object.keys(operators), ["string", "number", "date", "datetime", "boolean", "enum", "array", "arrayWithValues", "typedArray", "object"]);
const list = (field) => api.operatorsFor(field).map(({ name, valueShape }) => ({ name, valueShape }));
assert.deepEqual(list({ name: "f", label: "F", dataType: "string" }), operators.string);
console.log("npm ./operators.json: ok");
`,
  );
  for (const file of ["node-cjs.cjs", "node-esm.mjs", "web-node.mjs", "operators.mjs"]) run(file);
  // Compile the installed archive, including rejected invalid report states, for every entry.
  // 针对安装后的归档验证各入口类型，并确认非法报告状态被编译器拒绝。
  const consumer = readFileSync(join(root, 'fixtures/report-consumer.ts'), 'utf8');
  for (const [name, entry] of [['root', '@axclogo/eval'], ['web', '@axclogo/eval/web'], ['node', '@axclogo/eval/node']]) {
    writeFileSync(join(directory, `${name}.ts`), consumer.replaceAll("'@axclogo/eval'", `'${entry}'`));
  }
  for (const [module, resolution] of [['NodeNext', 'NodeNext'], ['ESNext', 'Bundler']]) {
    execFileSync('npm', ['exec', '--yes', '--package=typescript@5.9.3', '--', 'tsc',
      '--strict', '--exactOptionalPropertyTypes', '--noEmit', '--target', 'ES2022',
      '--module', module, '--moduleResolution', resolution, 'root.ts', 'web.ts', 'node.ts'],
      { cwd: directory, stdio: 'inherit' });
  }
  console.log('npm TypeScript: all report entry points, narrowing and rejected states passed');
} finally {
  rmSync(directory, { recursive: true, force: true });
}
