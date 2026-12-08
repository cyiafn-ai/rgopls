# crates/goconstant/src/tests

- `mod.rs` reads the tables of upstream's `value_test.go`, which is
  included from the third-party tree, and has upstream's helpers `val`
  and `eql`.
- `numbers.rs` is `TestNumbers`: integer, float and imaginary literals
  that must be equal.
- `ops.rs` is `TestOps`: the table of operations and results.
- `strings.rs` is `TestString`, `TestStringLen` and the tests of long
  concatenations.
- `values.rs` is `TestFractions`, `TestBytes`, `TestUnknown`,
  `TestMakeFloat64`, `TestMake` and `TestBitLen`.
- `recorded.rs` runs the programs of the records and compares what is
  observed with Go's answers.
- `recorded.tsv` is what the recorder wrote with `-gate`: Go's answers
  for 10,332 observations.

A record is what is observed and a program, then Go's answer. A program
is words run on a stack: `int:0x10` is a literal, `binary:+` takes two
values and puts their sum there, `dup` repeats the value on top. `run`
has every word, and the recorder's `main.go` has the same list. What is
observed is `value` (the kind, the form and the exact text), `string`,
`nums` (six accessors) or `misc` (four more). Where the program panics
in Go the answer is `panic`, or `zero` for a division by zero.

The records have three parts: every literal of the recorder's tables,
every operator on every pair of a grid of values of each form, and
random programs up to three operations deep. A new function gets a word
in the recorder and in `run`.
