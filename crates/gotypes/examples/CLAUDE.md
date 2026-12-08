# crates/gotypes/examples

- `bench.rs` times what a type checker does with this crate: declaring
  1,000 names in a package, making types, signatures, structs and
  defined types with methods, looking names up in one scope and through
  nested scopes, writing types and objects, comparing two types of a
  kind, asking whether a struct is comparable, computing type sets,
  and measuring structs. Its first two lines are
  the memory that 100,000 declarations and 100,000 signatures hold. The
  crate's `tools/gobench/main.go` is the same program for Go's
  `go/types`. The crate's `CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. `store/new` has no line in Go.
