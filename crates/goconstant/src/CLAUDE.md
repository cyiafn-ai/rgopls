# crates/goconstant/src

- `lib.rs` names the modules and exports the functions, under the names
  of Go's in snake case.
- `value.rs` is `Value` and the forms it has, the `make_` functions, and
  the rules that choose a form: Go's `makeInt`, `makeRat`, `makeFloat`
  and `makeComplex`.
- `text.rs` is the value of a string, which may be a concatenation not
  carried out yet: Go's `stringVal`.
- `literal.rs` is `make_from_literal`.
- `ops.rs` is `unary_op`, `binary_op`, `shift` and `compare`, and
  `matched`, which brings two operands to one form: Go's `match`.
- `convert.rs` is `to_int`, `to_float`, `to_complex`, `make_imag`, `real`,
  `imag`, `num` and `denom`.
- `access.rs` reads a value out: `bool_val`, `string_val`, `int64_val`,
  `float64_val`, `sign`, `bit_len`, `bytes` and the others.
- `show.rs` is the text of a value: `Display` is Go's `String` and
  `exact_string` its `ExactString`.
- `misuse.rs` is `Misuse`, what a function returns where Go panics.
- `tests/` holds upstream's tests and the comparison with Go.

## The forms of a value

The form is part of the answer: `ToInt`, `String` and what a later
operation returns depend on it, and the recorded tests compare it.

- An integer is `Int64` whenever it fits, else `Int`.
- A fraction is a `Rat` while its numerator and its denominator have
  fewer than 4,096 bits. Beyond that it is a `Float` of 512 bits. A float
  literal is a `Rat` where its exponent is within 4,096, also in base 2.
- A `Float` is never a negative zero and never an infinity: an infinity
  is the unknown value.
- A complex value has two parts, each an integer, a fraction or a float.
- An operation on two forms brings the simpler one up to the other.
  Where that cannot be, because one operand is no number, Go carries on
  with the simpler operand on both sides, and so does `matched`:
  `binary_op` of `true`, `&&` and `5` is `true`. The type checker never
  asks that, but it is what Go answers.

## Differences from Go

- Where Go panics, a function returns `Err(Misuse)`: `Undefined` for an
  operator or an accessor that does not fit the operands, and
  `DivisionByZero`. Go has two texts for a division by zero, one from the
  runtime for `%` and `/=` on small integers. Here it is one error.
- `Make` is `Value::from`, and `Val` is the enum `Val`.
- A string is bytes, as a Go string is: `string_val` returns
  `Arc<[u8]>`, and `make_string` takes bytes.
- `make_from_literal` has no third argument. Go's must be zero.
- The text of a float beyond the range of `f64` is computed with a
  logarithm and `powf`, as Go computes it with `math.Pow`. The two can
  differ in the last of the six digits. None of the 793,256 recorded
  answers does.

## What costs

A value is 16 bytes. A small integer and a boolean are in it; the other
forms are behind an `Arc`, so that a copy shares the number. A copy and
its drop are two atomic operations, about 20 ns on the machine of the
benchmark, where Go copies a pointer for nothing. `matched` therefore
borrows the operands and makes a new value only for the one it changes.
A string is behind a lock as in Go, because a concatenation is joined
when it is first read.
