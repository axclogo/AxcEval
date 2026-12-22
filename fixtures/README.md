# Protocol fixtures

`condition.fixtures.json` and `issue-codes.json` freeze validation behavior shared with the
condition editor. Evaluator-specific fixtures cover execution, simulation traces and
SQL compilation.

Observable protocol changes must update fixtures, tests, the changelog, and the package version together.

`plugin.json` covers the pre/plugin/post protocol. `plugin-errors.json` freezes plugin-specific issue codes and paths;
the shared condition issue-code catalog remains scoped to those protocols.
`fields.fixtures.json` freezes `condition_fields` and `plugin_fields` results and errors. Tests and both binding smoke
scripts also evaluate a record built from only the returned fields.

`operators.json` freezes the built-in operator list per data type (`{name, valueShape}`) and is published as `@axclogo/eval/operators.json`. A Rust test requires `operators_for` to match it exactly; regenerate with `cargo test -p axc-eval --test operators_protocol regenerate -- --ignored` and update the changelog.
