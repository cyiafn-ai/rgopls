# Upstream Go test data

Files copied without change from the Go distribution. `crates/gosyntax`,
`crates/gofmt`, `crates/goconstant` and `crates/gotypes` are tested
against them.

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
- `src/go/printer/` holds the tests of `go/printer`: 47 files.
  `printer_test.go` has the table of `TestFiles` and the tests that the
  Rust tests are ported from, `performance_test.go` and `example_test.go`
  are its other tests, and `testdata/` is upstream's `testdata/`: 44
  inputs and golden files.
- `src/go/format/` holds the tests of `go/format`: 3 files.
  `format_test.go` has the table of partial sources.

- `src/go/constant/` holds the tests of `go/constant`: `value_test.go`,
  whose tables the tests of `crates/goconstant` read.

- `src/go/types/` holds two files of the tests of `go/types`:
  `object_test.go` and `exprstring_test.go`. `crates/gotypes` has
  `TestIsAlias` of the first, ported by hand, and reads the table of
  the second for `TestExprString`. The other tests of the first file,
  and the other 33 test files of the package, need the type checker
  and come with it.

## Rules

- Never edit a file here. A test that a crate fails is fixed in the
  crate.
- `.gitattributes` at the root turns off line-ending conversion for this
  tree.
- To move to a newer Go, copy the same files from the new toolchain's
  `src/go/parser/`, `src/go/printer/`, `src/go/format/`,
  `src/go/constant/` and `src/go/types/`, then update the version and
  file counts above and in the tests that assert them, and record the
  seeds of `crates/gofmt` again.
