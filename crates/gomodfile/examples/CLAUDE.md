# crates/gomodfile/examples

- `bench.rs` times `parse`, `File::parse`, `format` and the three edits
  gopls makes on a `go.mod` file with 24 requirements and on one with
  2,000, and weighs the tree and the `File` of one with 200,000.
  `../tools/gobench/main.go` is the same program for Go's `modfile`.
  `../CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name and
the same file, so that the two outputs join line by line. Each case prints
the work it did, and the two programs must print the same work.
