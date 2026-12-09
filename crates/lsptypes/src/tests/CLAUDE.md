# crates/lsptypes/src/tests

- `mod.rs` decodes recorded parameters and compares the outcome with
  Go's: `seeds.tsv` in the gate, and a recording of the Go program when
  `LSPTYPES_GO_FIXTURES` names one. It also walks the table from every
  type that parameters are decoded into.
- `print.rs` writes a decoded value in the notation of the recorder,
  through the public readers of `Value` only.
- `values.rs` tests those readers one by one: what each gives for its
  own type, for a nil pointer, for a union, and for a type it is not
  meant for.
- `seeds.tsv` is Go's answer for parameters that were picked or written
  to reach every rule of the decoder. A record is two Go string
  literals with a tab between: the name of a type, a space and the
  parameters, then `V` and the value, `E` and the error, or `P` and the
  panic. A plus sign after the name of the type makes the parameters a
  stream, and the answer a line for each value, the error last. An
  exclamation mark asks for the first value of the stream alone. It is
  written by the Go program with `-answer`, never by hand.

The notation writes a value so that two values look the same exactly
when no Go code can tell them apart: a nil slice is `nil` and an empty
one `[]`, a pointer is `&` and its value, a union is the number of the
alternative it holds, and a struct shows the fields that are not zero.
A time is the exception: it is written `time` whatever it is, because
only its text is kept here.
