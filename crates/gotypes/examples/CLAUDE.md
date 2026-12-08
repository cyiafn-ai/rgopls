# crates/gotypes/examples

- `bench/` is the benchmark, the example `bench`: it times what a type
  checker does with this crate. The crate's `tools/gobench` is the same
  program for Go's `go/types`, and the crate's `CLAUDE.md` says how to
  run and compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. `store/new` has no line in Go.
