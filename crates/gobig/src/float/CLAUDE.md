# crates/gobig/src/float

`Float`, Go's `big.Float`, as far as `go/constant` uses it.

- `mod.rs` is the type and its public functions, the order and `==`.
- `round.rs` makes every float: `nearest` rounds a number of any length
  times a power of two, Go's `round` and `setExpAndRound`. `Rounding` is
  a precision and a `Mode`, `Accuracy` says where a result lies against
  the exact value.
- `arith.rs` has `add` (which is `sub` with a sign turned), `mul` and
  `quo`.
- `convert.rs` goes from and to `f64`, `f32`, `Int` and `Rat`, and writes
  the exact text, Go's `%p` form: `0x.cp+65`.
- `parse.rs` reads a literal: Go's `Float.Parse` with base 0.

## Differences from Go

- A value is exact and has no precision or mode of its own. Go's `Float`
  carries those of the results written into it; here an operation that
  rounds takes a `Rounding`. Go's `x.SetPrec(p)` is `x.rounded(..)`.
- A precision of 0 means 1. Go gives it a meaning of its own, "take the
  precision from the operands", which `go/constant` never uses.
- Three modes are here: `NearestEven`, `ToZero` and `AwayFromZero`.
  `go/constant` uses no other.
- Where Go panics with `ErrNaN` the operation returns `None`: infinity
  minus infinity, zero times infinity, zero by zero, infinity by
  infinity, a float from a NaN.
- An exponent below Go's smallest gives a zero and one above Go's largest
  an infinity, as in Go. `parse` returns `None` there, as Go's returns an
  error.

## What must stay true

- One value has one form: the top bit of the mantissa is set and its
  lowest word is not zero. `==` and the order compare words, so `nearest`
  is the only place that builds a finite float, and its `mantissa` brings
  the words to that form. The recorded tests parse the text of every
  result back and ask for `==`.
- A sum of numbers far apart does not shift the larger one up to the
  smaller. Go does, and a sum of two numbers whose exponents are
  billions apart then takes gigabytes. `arith::combine` keeps two bits beyond the precision and
  marks the rest as `inexact`, which rounds the same way.
- A decimal literal is not rounded once from its exact value. Go scales
  the digits by a power of five computed with 64 bits more than asked
  for, and `parse` does the same, so that a literal with thousands of
  digits rounds as in Go, wrong last bit included.
- `to_f64` and `to_f32` answer as Go does for a number with the
  smallest exponent of all, `-2147483648`: an infinity, or a zero where
  the rounding carries. Go subtracts one from the exponent in 32 bits
  and it wraps around. `go/types` reads these answers to decide whether
  a constant fits a `float64`, so the port wraps too
  (`convert::nearest`).
