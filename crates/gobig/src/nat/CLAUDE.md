# crates/gobig/src/nat

Natural numbers: Go's `nat`. A number is a slice of 64-bit words from the
least significant up, with no zero word at the top, so zero is the empty
slice. Every function takes numbers in that form and returns them in it.
There is no type around the slice: `Int`, `Rat` and `Float` are the types,
and this module is their arithmetic.

- `mod.rs` has what is one pass over the words: `trim`, `cmp`, `add`,
  `sub`, `shl`, `shr`, `bit_len`, `trailing_zeros`, and what rounding
  asks of a number: `bit`, `sticky` for "is any bit below this one set",
  and `top_aligned` for a mantissa. `add_into`, `sub_into` and `shr_into`
  take the number by value and answer in its memory: a float is rounded
  without a new allocation.
- `words.rs` has the loops that the rest is built from, Go's `arith.go`:
  add and subtract with a carry, multiply by a word, and `Divisor`, which
  divides by a word with a reciprocal instead of a division.
- `bits.rs` has `and`, `and_not`, `or` and `xor`.
- `mul.rs` has `mul`, `mul_add_word` and `pow`. `mul` of one slice with
  itself, the same memory and not only the same value, is Go's
  `basicSqr` from twelve words up.
- `div.rs` has `div_rem`: Knuth's Algorithm D, as Go's `divBasic`.
- `gcd.rs` has `gcd`: Lehmer's algorithm, as Go's `lehmerGCD`. A run of
  steps writes the next pair into two buffers that then change places
  with the pair, so the loop allocates nothing.
- `text.rs` reads a number from text, Go's `nat.scan`, and writes one in
  decimal.

The loops use `carrying_add`, `borrowing_sub`, `carrying_mul` and
`carrying_mul_add` of `u64`, which compile to the add-with-carry and wide
multiply instructions. They walk two slices with `zip`, never by index,
so there is no bounds check in a loop.

`text::scan` is Go's scan with base 0, where the prefix chooses the base.
Its three results are the value read as if it had no point, the base, and
the number of digits after the point. Go returns that last one negated.
