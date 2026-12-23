import {
  copyFileSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";

const path = new URL("../dist/package/package.json", import.meta.url);
const manifest = JSON.parse(readFileSync(path, "utf8"));
const cargoManifest = readFileSync(
  new URL("../Cargo.toml", import.meta.url),
  "utf8",
);
const version = cargoManifest.match(/^version = "([^"]+)"$/m)?.[1];
const tag =
  process.env.GITHUB_REF_TYPE === "tag"
    ? process.env.GITHUB_REF_NAME
    : undefined;

if (!version || !/^\d+\.\d+\.\d+$/.test(version))
  throw new Error("Cargo workspace version must be stable SemVer");
if (tag && tag !== `v${version}`)
  throw new Error(`Release tag ${tag} does not match Cargo ${version}`);

manifest.name = "@axclogo/eval";
manifest.version = version;
manifest.description =
  "Deterministic WebAssembly evaluator for typed condition trees and plugin decision plans";
manifest.license = "Apache-2.0";
manifest.repository = {
  type: "git",
  url: "git+https://github.com/axclogo/AxcEval.git",
};
manifest.homepage = "https://github.com/axclogo/AxcEval#readme";
manifest.bugs = { url: "https://github.com/axclogo/AxcEval/issues" };
manifest.keywords = [
  "condition",
  "plugin",
  "evaluator",
  "rules",
  "typescript",
  "webassembly",
];
// Root (bundler) files stay as published in 0.3.x. `web/` and `node/` are separate
// wasm-pack targets copied next to them; `operators.json` is the public operator protocol.
// 根目录（bundler）文件与 0.3.x 保持一致；`web/`、`node/` 是另外两个 wasm-pack 目标，`operators.json` 是对外运算符协议。
const targets = {
  web: ["axc_eval_wasm.js", "axc_eval_wasm.d.ts", "axc_eval_wasm_bg.wasm"],
  node: ["axc_eval_wasm.js", "axc_eval_wasm.d.ts", "axc_eval_wasm_bg.wasm"],
};
const packageDirectory = new URL("../dist/package/", import.meta.url);
for (const [target, files] of Object.entries(targets)) {
  mkdirSync(new URL(`${target}/`, packageDirectory), { recursive: true });
  for (const file of files) {
    copyFileSync(
      new URL(`../dist/${target}/${file}`, import.meta.url),
      new URL(`${target}/${file}`, packageDirectory),
    );
  }
  writeFileSync(
    new URL(`${target}/package.json`, packageDirectory),
    `${JSON.stringify(
      {
        type: target === "web" ? "module" : "commonjs",
        main: "axc_eval_wasm.js",
        types: "axc_eval_wasm.d.ts",
      },
      null,
      2,
    )}\n`,
  );
}
copyFileSync(
  new URL("../fixtures/operators.json", import.meta.url),
  new URL("operators.json", packageDirectory),
);
manifest.files = [
  "axc_eval_wasm_bg.wasm",
  "axc_eval_wasm.js",
  "axc_eval_wasm_bg.js",
  "axc_eval_wasm.d.ts",
  "web/",
  "node/",
  "operators.json",
];
manifest.exports = {
  ".": {
    types: "./axc_eval_wasm.d.ts",
    import: "./axc_eval_wasm.js",
    default: "./axc_eval_wasm.js",
  },
  "./web": {
    types: "./web/axc_eval_wasm.d.ts",
    import: "./web/axc_eval_wasm.js",
    default: "./web/axc_eval_wasm.js",
  },
  "./web/axc_eval_wasm_bg.wasm": "./web/axc_eval_wasm_bg.wasm",
  "./node": {
    types: "./node/axc_eval_wasm.d.ts",
    require: "./node/axc_eval_wasm.js",
    default: "./node/axc_eval_wasm.js",
  },
  "./operators.json": "./operators.json",
  "./package.json": "./package.json",
};
copyFileSync(
  new URL('../crates/axc-eval-wasm/report.d.ts', import.meta.url),
  new URL('report.d.ts', packageDirectory),
);
manifest.files.push('report.d.ts');
// Replace generated any signatures with the shared contract; fail if generation changes.
// 用共享契约替换生成的 any 签名；生成结构变化时直接失败。
for (const target of ['', 'web/', 'node/']) {
  const declaration = new URL(`${target}axc_eval_wasm.d.ts`, packageDirectory);
  let text = readFileSync(declaration, 'utf8');
  for (const name of ['reportCondition', 'skipCondition', 'reportPlugin']) {
    const pattern = new RegExp(`^export function ${name}\\([^\\n]*\\): any;\\r?$`, 'gm');
    if ([...text.matchAll(pattern)].length !== 1) throw new Error(`Expected one generated declaration for ${name}`);
    text = text.replace(pattern, '');
  }
  const prefix = target ? '../' : './';
  writeFileSync(declaration, `${text}\nexport * from '${prefix}report.js';\n`);
}
manifest.publishConfig = {
  access: "public",
  registry: "https://registry.npmjs.org",
};
writeFileSync(path, `${JSON.stringify(manifest, null, 2)}\n`);
copyFileSync(
  new URL("../LICENSE", import.meta.url),
  new URL("../dist/package/LICENSE", import.meta.url),
);
copyFileSync(
  new URL("../crates/axc-eval-wasm/README.md", import.meta.url),
  new URL("../dist/package/README.md", import.meta.url),
);
