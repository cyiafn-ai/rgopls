# crates/goconstant/examples

- `bench.rs` times what a type checker does with constants: reading a
  literal of each kind, the operations on small integers, on the
  fractions of `math.Pi` and `math.E`, on floats and complex numbers, and
  string concatenation. `../tools/gobench/main.go` is the same program
  for Go's `go/constant`. `../CLAUDE.md` says how to run and compare
  them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line.
