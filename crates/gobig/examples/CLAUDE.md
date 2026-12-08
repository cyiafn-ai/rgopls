# crates/gobig/examples

- `bench.rs` times the operations a type checker does with constants:
  integers of 256 bits, the fractions of `math.Pi` and `math.E`,
  numbers at the 4,096 bits where `go/constant` stops using fractions,
  and floats of 512 bits, the precision `go/constant` rounds to.
  `../tools/gobench/main.go` is the same program for Go's `math/big`.
  `../CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line.
