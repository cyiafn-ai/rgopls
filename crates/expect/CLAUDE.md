# crates/expect

The notes of a marker test: the `//@name(args)` comments that say what the
test does and expects. A port of `golang.org/x/tools/internal/expect`, which
upstream's marker runner reads every test file with.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` scans Go
  and unquotes literals, `goregexp` compiles `re"..."` arguments, and
  `gomodfile` reads `go.mod` and `go.work` files. `txtar` and `hexcode` are for tests only.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what Go's package returns
  for the vendored marker tests and for broken copies of them. Its module
  path sits under `golang.org/x/tools`, which is what lets it import an
  internal package.

## Checking against Go

After changing the parser, compare with Go itself:

```sh
(cd crates/expect/tools/gofixtures && GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod \
    go run . ../../../../third_party/gopls/marker/testdata 80 > /tmp/expect.tsv)
EXPECT_GO_FIXTURES=/tmp/expect.tsv cargo test -p expect fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 142,933 inputs agreed, 44,400 of them rejected by both.
The program also prints the number of notes in the vendored tests, which
`src/tests.rs` asserts. `go run . -` answers hand-written cases from
standard input, for new rows of the table in `src/tests.rs`.

## Differences from Go, on purpose

- A string argument whose escapes spell bytes that are not UTF-8, such as
  `"\xff"`, is an error. Go keeps the bytes. No vendored test has one.
- The message of an error is not Go's. Upstream's marker runner fails a
  test file with a broken note and shows the message to a person only.
- Go's `MatchBefore` is not ported: the marker runner has its own search.
