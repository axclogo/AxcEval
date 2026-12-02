# AxcEval Agent Guide

This guide applies to everyone and every agent working in this repository. Follow it together with
[`docs/ENGINEERING.md`](docs/ENGINEERING.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md). Where they conflict, the stricter
rule wins.

## 1. Code Quality

Remember: code is liability, functionality is value. Do not introduce junk, temporary, legacy, dead, or duplicated code.

Code should stay as concise as possible without sacrificing readability, extensibility, or robustness. Do not trade clear
structure for fewer lines, and do not add abstractions that do not remove real complexity.

Code comments must be bilingual in English and Chinese. Comments should explain design intent, boundaries, complex logic,
or non-obvious behavior only. Do not add empty comments that merely restate the code.

### Rust Coding Standard

- Formatting follows `rustfmt.toml` (`max_width = 120`). `cargo fmt --all --check` must pass, and Clippy must report zero
  warnings under `-D warnings`. Do not hide warnings with `allow`.
- Functions stay within 50 lines and take no more than 5 parameters. Split them instead of squeezing.
- Naming: functions and variables use snake_case, types use PascalCase, constants use UPPER_CASE. camelCase protocol
  names appear only at the serialization boundary.
- Production code does not use `unwrap` or error-swallowing `ok()`. `expect` and `unreachable!` are allowed only for
  invariants that validation has already proven, and the message must name the invariant.
- Every dependency needs a reason. Remove unused or duplicated declarations, such as the same crate in both
  `[dependencies]` and `[dev-dependencies]`.

### Scripts (JavaScript / Python)

- Node scripts are ESM (`.mjs`). Use `.cjs` only when `require` must load a generated artifact. Do not add third-party
  npm dependencies.
- Python scripts: keep code compact; one blank line between methods and between classes; lines at or below 120
  characters; Tab indentation; short single-line `"""Concise description"""` comments, with inline comments at the end of
  the line.
- Python naming: variables and functions lower_snake_case, classes PascalCase, constants UPPER_CASE, private members with
  a single leading underscore. Import order is standard library, third-party, local, separated by one blank line.
- Python functions stay within 50 lines and 5 parameters, and catch specific exception types. Prefer f-strings and direct
  boolean checks such as `if items:`.
- Python dependencies and environments go through `uv` only (`uv venv`, `uv pip install --python <env>/bin/python ...`).
  Do not use `pip` or any other package-manager entry point.

## 2. Failure Policy

Do not add any fallback, degradation, silent skip, or forced continuation for fatal configuration errors, runtime errors,
or workflow errors.

Invalid configuration must fail directly. Missing resources must fail directly. Plugin load failures must fail directly.
Missing plugin dependencies must fail directly. Plugin hook failures must fail directly. In this repository that means:
invalid catalogs, invalid conditions, invalid plugin plans, mistyped records, missing SQL column mappings, and exceptions
thrown by evidence callbacks all surface to the caller as structured errors and are never treated as a negative match.

The engine must not pay for any host misuse. Do not hide host errors through fallbacks, compatibility with invalid
patterns, or automatic correction of invalid input. If the host uses the engine incorrectly, fail or raise directly. Do
not coerce types, guess delimiters or locales, or fill in defaults.

Explicit, user-visible, semantically clear strategies are allowed, such as protocol defaults and empty-value semantics that
the documentation states (an unavailable JSON source takes part in condition operators as empty). They must not hide
configuration errors or fatal runtime failures.

Do not keep legacy aliases, compatibility entry points, or parallel evaluators. Change public behavior through Semantic
Versioning, fixtures, documentation, and migration notes, and delete the old implementation outright.

After an error is reported, first verify whether it is a real bug. Once confirmed, the fix must include matching tests that
cover the reproduction path and the corrected behavior. SQL issues must be verified against real ClickHouse / DuckDB
semantics, not only by reading the generated string.

## 3. Module Boundaries

Every module must have a clear responsibility boundary. Do not mix the core, bindings, protocol files, and release
scripts.

| Module | Responsibility | Must not |
| --- | --- | --- |
| `crates/axc-eval` | The only semantic implementation: validation, evaluation, simulation, SQL compilation, plugin gates | Any network, filesystem, database, clock, environment, or model I/O |
| `crates/axc-eval-python`, `crates/axc-eval-wasm` | Type conversion and callback forwarding only, delegating to the core | Duplicating or altering any semantics |
| `fixtures/` | Executable evidence of public protocols; `operators.json` is the single source of truth for built-in operators | Changes made to suit one consumer |
| `scripts/` | Release, packaging, and smoke verification | Implementing business semantics |
| `docs/` | Protocol and process documentation | Statements that disagree with the code |

The host supplies records, plugin results, SQL column mappings, and optional callbacks, and owns persistence, timestamps,
actors, redaction, access control, and retention. The core never discovers, fakes, or substitutes these resources. If one
is missing, fail.

Plugins are executed by the caller. Eval only validates the plan and evaluates before and after the call. It never loads,
invokes, or embeds a plugin implementation, model client, key, or network request.

Public protocols (`operators.json`, `fixtures/*.json`, issue codes, error kinds) change only together with fixtures, tests,
the changelog, and documentation. Consumers such as UIKit align to the protocol; Eval does not change its semantics to
suit a consumer.

The `@axclogo/eval` npm package is published only through Trusted Publisher, with no token or token fallback. The
repository owner decides whether to publish; agents only prepare artifacts and state the command.

## 4. Before Handoff

All of the following must pass before handoff. Do not weaken any gate:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo llvm-cov -p axc-eval --all-targets --fail-under-lines 98
uv venv --python 3.11 && uv pip install --python .venv/bin/python 'maturin>=1.9,<2'
.venv/bin/maturin develop --release --manifest-path crates/axc-eval-python/Cargo.toml
.venv/bin/python scripts/smoke-python.py
wasm-pack build crates/axc-eval-wasm --release --target nodejs --out-dir ../../dist/node
node scripts/smoke-wasm.cjs dist/node/axc_eval_wasm.js
node --test scripts/check-npm-publish.test.mjs
```

When the npm package shape changes, also build the bundler, web, and nodejs targets and run
`node scripts/package-wasm.mjs`, `node scripts/check-npm-publish.mjs dist/package/package.json --package-only`,
`npm pack`, and `node scripts/smoke-npm-package.mjs <tgz>`. Generated output (`dist/`, `target/`, `.venv/`) stays out of
commits.
