# crates/gobig/src

- `lib.rs` names the modules and exports `Int`, `Rat`, `Float` and the
  types of a rounding.
- `nat/` is the arithmetic on natural numbers that everything else is
  built from: Go's `nat`.
- `int/` is `Int`, Go's `big.Int`.
- `rat/` is `Rat`, Go's `big.Rat`.
- `float/` is `Float`, Go's `big.Float`.
- `scan.rs` reads the sign and the exponent of a number in text, for
  `Int::parse`, `Rat::parse` and `Float::parse`: Go's `scanSign` and
  `scanExponent`. `literal` takes a floating-point literal apart into
  digits, a power of five and a power of two, for the last two.
- `ieee.rs` takes an `f64` apart and puts a mantissa and an exponent
  together as the bits of an `f32` or `f64`. The caller rounds first:
  `Layout::exactly` only drops zeros. The workspace forbids `as`, so a
  float is built from its bits.
- `tests/` compares with Go's recorded answers.

## Differences from Go

- A value never changes. Go's methods write into their receiver so that a
  caller can reuse its memory; `go/constant` makes a new number for every
  result, so an operation here returns one. `x.add(&y)` is Go's
  `new(big.Int).Add(x, y)`.
- Where Go panics, the operation returns `None`: a division by zero, a
  fraction with a denominator of zero.
- `Int::parse`, `Rat::parse` and `Float::parse` are Go's `SetString`
  with base 0 only, the one `go/constant` calls.
- A `Rat` always stores its denominator. Go stores none for an integer
  until it is asked.
- Zero has one form in `Int` and `Rat`, so `==` and `Hash` are derived.
  A `Float` has two zeros that are equal: see `float/CLAUDE.md`.

## Sizes

The algorithms are the simple ones: schoolbook multiplication, Knuth's
division, and printing by repeated division, each quadratic in the length
of a number. A number times itself, the same value on both sides as Go
tells it, is squared at half the work from twelve words up, and a
fraction times itself is not reduced. Go switches to Karatsuba's multiplication above 40 words and
to recursive division and printing above 100. A type checker does not get
there: `go/types` rejects an integer constant above 512 bits and
`go/constant` turns a fraction into a float once a part of it passes 4,096
bits, which is 64 words. Add the faster algorithms when a caller appears
that works above 100 words. Until then a number of a million digits is
slow here: seconds where Go takes milliseconds.

The greatest common divisor is Lehmer's, as in Go, because every operation
on a fraction ends in one and Euclid's is several times slower on numbers
of four words.
