# crates/goregexp

Regular expressions with the syntax and the matching rules of Go's `regexp`
package. gopls matches text with that package, and its tests use it to find
positions and to check diagnostics and messages, so the test runner and the
server both need an engine that accepts the same patterns and reports the
same matches and groups.

- `Cargo.toml` inherits everything from the workspace. `gounicode` supplies
  Go's case folding, letter and digit classes and UTF-8 decoding. `gosyntax`
  and `txtar` are for tests only: they read the vendored marker tests and
  the fixture file.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/main.go` is a Go program that records what Go's `regexp`
  answers for thousands of patterns and texts.
- `tools/gobench/main.go` is the benchmark again, for Go's `regexp`.

## Checking against Go

The behaviour to match is Go 1.27's. After changing the parser, the compiler
or the matcher, compare with Go itself:

```sh
GOTOOLCHAIN=go1.27.0 go run crates/goregexp/tools/gofixtures/main.go > /tmp/regexp.tsv
GOREGEXP_FIXTURES=/tmp/regexp.tsv cargo test --release -p goregexp fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 302,264 records agreed: 14,301 patterns, of which 3,400
fail to compile, with 255,263 searches and 32,700 replacements.

## Speed against Go

Measured on 2026-12-08 against Go 1.27's `regexp`, with the patterns and
the text of Go's own benchmarks. On 1 MiB of text this crate is between as
fast and twenty times faster, except for a plain literal, where Go's
assembly byte search wins by a quarter. On one line of source Go is 1.5 to
3 times faster, because it runs short inputs through a backtracker and a
one-pass matcher that this crate does not have yet. That is the next thing
to build here when a caller searches many short texts.

## Differences from Go, on purpose

- `\p{...}` and `\P{...}` do not compile. They need the tables of every
  Unicode category and script, which `gounicode` does not have yet. The
  error names the class. Nothing in gopls or its tests uses one.
- The limits on nesting depth (1,000) and program size are Go's, measured on
  this crate's syntax tree. Go factors common prefixes out of alternatives
  before it measures, so a pattern within a few levels of a limit can fall
  on the other side of it.
- `Regexp.Longest`, the POSIX syntax, and the `Reader`, `Func`, `Literal`
  and `Split` methods are not ported. Nothing needs them yet.
