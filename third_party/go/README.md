# Upstream Go test data

Files copied without change from the Go distribution. `crates/gosyntax` is
tested against them.

- Source: the `go1.27.0` toolchain, as the module
  `golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64` that
  `GOTOOLCHAIN=go1.27.0 go version` downloads. gopls v0.24.0 expects that
  release.
- `LICENSE` is the upstream licence (BSD 3-clause, The Go Authors). It covers
  everything in this directory.
- `src/go/parser/` holds the tests of `go/parser`: 37 files. `short_test.go`
  has the tables of short valid and invalid sources, `error_test.go` says
  how an `ERROR` comment marks the error a source must give,
  `parser_test.go` has the tests that the Rust tests are ported from, and
  `testdata/` is upstream's `testdata/`: 33 files that the error tests and
  the resolver tests read.

## Rules

- Never edit a file here. A test that `gosyntax` fails is fixed in
  `gosyntax`.
- `.gitattributes` at the root turns off line-ending conversion for this
  tree.
- To move to a newer Go, copy the same files from the new toolchain's
  `src/go/parser/`, then update the version and file counts above and in
  the tests that assert them.
