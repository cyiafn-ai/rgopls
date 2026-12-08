# crates/gobuild/examples

- `bench.rs` times `Package::import` on the directories named on its
  command line: from the disk, from memory, and from files that were
  scanned before. It also times `DirImports::scan` on those files. An argument that ends in `/...` is a whole tree as one
  case. The Go program in the `tools` directory of the crate, `gobench`,
  is the same for Go's `go/build`. The crate's `CLAUDE.md` says how to
  run and compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. Each case prints the work it did,
and the two programs must print the same work. `judge` and `imports` are
the exceptions: `go/build` reads every file each time, and the module
index that serves imports from memory is inside the `go` command.
