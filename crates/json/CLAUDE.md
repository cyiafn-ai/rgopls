# crates/json

JSON for the language server and its test tools: every LSP message, the
settings files and the expected output of tests go through it. It follows
Go's `encoding/json` in what it accepts, how it words errors and what bytes
it writes, because gopls is built on that package and editors see the result.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` supplies
  Go's rune and string quoting for error text. `txtar` is a dev-dependency,
  for the test that reads the vendored marker tests.
- `src/` holds the code.
- `tools/gofixtures/main.go` is a Go program that records what Go's
  `encoding/json` does with thousands of inputs.

## Checking against Go

The behaviour to match is Go 1.27's, the version gopls v0.24.0 is built with.
Its `encoding/json` words errors and counts offsets differently from older
releases. After changing the parser or the writer, compare with Go itself:

```sh
(cd crates/json/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run main.go \
    ../../../../third_party/gopls/marker/testdata > /tmp/json.tsv)
JSON_GO_FIXTURES=/tmp/json.tsv cargo test -p json fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 44,511 inputs agreed.

## Differences from Go, on purpose

- Nesting is limited to 1,000 levels, not 10,000, so that the recursive
  operations on a parsed value (drop, compare, write, `into_owned`) cannot
  exhaust a thread's stack.
- A number too large for an `f64` parses as infinity; Go returns an error.
- NaN and infinite floats are written as `null`; Go returns an error.
