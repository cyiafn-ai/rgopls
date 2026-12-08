# crates/gomodfile

`go.mod` and `go.work` files as Go reads and prints them: a port of
`golang.org/x/mod/modfile` at v0.41.0, the release gopls v0.24.0 is built
with. gopls parses these files for diagnostics, hover, links, code lenses
and formatting, and its test notes in them are found through the same
parser, so positions, error messages and printed output must be Go's.

The crate has the syntax half: `read.go` and `print.go`. The directives
(`rule.go`, `work.go`) are built on it.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes a
  character in an error message as Go does, `gounicode` says which
  characters are printable or white space, and `txtar` is for tests only:
  it opens the marker tests.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 120,000 texts. It is its own Go module, because it imports
  `golang.org/x/mod`. Nothing in the gate builds it.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modfile.tsv)
GOMODFILE_FIXTURES=/tmp/modfile.tsv cargo test --release -p gomodfile fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 120,000 answers agreed: 94,849 trees with every
position, token, comment and the formatted file, and 25,151 errors with
their positions.

## What is left out

- `ModulePath`, which the `go` command uses and gopls does not.
- `Comments.After`. Nothing in x/mod or gopls ever fills it, so a node
  has `before` and `suffix` only.
- The edits (`addLine`, `updateLine`, `Cleanup`). gopls makes three of
  them, to drop a requirement, add a replacement and set the requirements.
  The tree is ready for them: a token is a range of one buffer that the
  tree owns, so an edit can append new text to it.
