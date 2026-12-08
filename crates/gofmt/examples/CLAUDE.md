# crates/gofmt/examples

- `bench.rs` times `source` and `print_file` on the Go files named on its
  command line, and for the first file says how much memory formatting
  needs at its peak. `../tools/gobench/main.go` is the same program for
  Go's `go/format` and `go/printer`. `../CLAUDE.md` says how to run and
  compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. The work of a case is the bytes
it wrote, and the two programs must print the same work: that is also a
check that both formatted the file.
