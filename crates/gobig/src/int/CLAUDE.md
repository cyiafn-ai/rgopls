# crates/gobig/src/int

- `mod.rs` is `Int`: a sign and an absolute value in the form of
  `crate::nat`. It has the constructors, `parse`, the accessors, the
  arithmetic, the shifts, the order and the decimal text.
- `logic.rs` has `and`, `and_not`, `or` and `xor` on integers of either
  sign. They act on the two's complement of a negative value, as Go's do,
  through the identity that the complement of `-x` is `!(x - 1)`.

Division is Go's `Quo` and `Rem`, which round toward zero like Go's `/`
and `%`. Go's `Div` and `Mod`, which round to the floor, are not here:
`go/constant` does not call them.

`to_i64` of a value that does not fit returns the low 64 bits with the
sign applied, as Go's `Int64` does. `go/constant` returns that value
beside a `false`, so it is part of what must agree.
