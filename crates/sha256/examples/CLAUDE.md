# crates/sha256/examples

- `bench.rs` times `digest` on inputs of 1 KiB, 16 KiB and 1 MiB.
  `../tools/gobench/main.go` is the same program for Go's
  `crypto/sha256`. `../CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name,
so that the two outputs join line by line.
