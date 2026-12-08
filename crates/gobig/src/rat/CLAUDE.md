# crates/gobig/src/rat

- `mod.rs` is `Rat`: a numerator that carries the sign and a denominator
  above zero, in lowest terms. `reduced` is the one place that brings a
  fraction to lowest terms, Go's `norm`, and every constructor and
  operation ends in it.
- `parse.rs` is `Rat::parse`, Go's `SetString`: `a/b`, or a
  floating-point literal of any base with a decimal or a binary exponent.
- `float.rs` rounds a fraction to the nearest `f32` or `f64`: Go's
  `quotToFloat32` and `quotToFloat64`, as one function over the layout of
  the float.

`mul` of a fraction with itself, the same value in memory, squares both
parts and skips `reduced`: the square of a fraction in lowest terms is
in lowest terms. Go does the same, and `x * x` on one constant gets
there.

`parse` refuses a literal whose value needs a power of five above
1,000,000 or a power of two above 10,000,000, as Go does, and checks both
before it computes either.

`float::nearest` rounds twice where the value is below the smallest
subnormal float: once to the bits of a normal mantissa and once to the
float. Go does the same, and the result is Go's, not the nearest float to
the fraction.
