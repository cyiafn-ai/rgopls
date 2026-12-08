# crates/gosyntax/examples

- `bench.rs` times the scanner and the parser on the Go files named on its
  command line, weighs the tree each one leaves, and for the first file
  says how much memory the parse needs at its peak.
  `../tools/gobench/main.go` is the same program for Go's `go/scanner`
  and `go/parser`. `../CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. Each case prints the work it did,
and the two programs must print the same work.
