---
name: Go constants and big numbers (gobig, goconstant)
description: Read before using or changing gobig or goconstant, or building the type checker on them
---

Thread "Build Go constants and big numbers", 2026-12-08. `crates/gobig` landed as PR 51 (main 01c98ba), `crates/goconstant` as PR 53 (merged, main bfb05ce); the lead thread was told. Each crate's `CLAUDE.md` holds the design, differences from Go, commands, benchmark table and break tally. Only what they do not say is here.

Use:
- `gobig`: `Int`, `Rat`, `Float`, immutable; `Option` where Go panics; a float operation takes `Rounding { precision, mode }`.
- `goconstant`: `Value` (16 bytes, `Clone` shares), `make_*`, `make_from_literal(text, Token)`, `binary_op`, `unary_op`, `compare`, `shift`, `to_int`/`to_float`/`to_complex`, accessors return `Result<_, Misuse>` where Go panics (`Undefined`, `DivisionByZero`). A string is bytes (`Arc<[u8]>`).
- Added elsewhere: `gosyntax::literal::format_float` (strconv.FormatFloat 'g', ties to even like Go), `unquote_char`; `recorded::within`, `compare_within(limit, recorded, answer)`.
- Known latent difference outside these crates: `crates/json/src/write.rs` `push_float` uses Rust's shortest float text, which can differ from Go on an exact tie. `format_float` is right.

Go quirks ported (each has records):
- A decimal float literal is scaled by a power of five rounded to prec+64 bits.
- `Float64`/`Float32` subtract 1 from the exponent in int32, so exponent -2147483648 wraps.
- `UnaryOp(SUB, floatVal)` rounds into 512 bits, which matters for a `Make(*big.Float)` with more precision.
- go/constant's float text has a `>= 10` mantissa branch that cannot happen; it is not ported.

Performance lessons:
- An `Arc` clone plus drop is about 20 ns here; Go copies a pointer for nothing. Borrow operands (`Cow`) and build a new value only for the one that changes. Remaining gaps against Go are all of this kind (`rat/tofloat`, string cases, a chain of 1,000 concatenations is 0.6x).
- `x * x` is recognised by `std::ptr::eq` on the operands (Go does the same by pointer); squares from 12 words use `sqr`.
- No allocation where Go has none was what beat Go: GCD swaps two buffers, floats round in the memory of their digits.
- Go's inner loops are assembly: a 64-word square is 0.9x and stays there without `unsafe`.

Proof lessons:
- A second rounding pass can hide a break in the first: check the round trip (`parse(text(result)) == result`) in the recorded answer.
- A random gate record can be slow in a debug build (a 700,000-digit exponent took 16 s): the gate recorder drops answers over 20,000 bytes.
- goconstant's recorder runs small stack programs (`int:..`, `binary:+`, `call:ToInt`, `dup`) and records four observations of the result; a grid of every operator on every pair of forms found more than random programs did. A new function needs a word in `main.go` and in `tests/recorded.rs`.
- First break run on goconstant: `&&`/`||`, the rounding slack of `to_int` and one side of a string chain had no record, although 793,094 random answers agreed. Random programs miss what a table of pairs covers.
- Break tool is `/tmp/breaks/run.py <crate> <workers>` (lost with the container; a script of one-line operator, literal and bound edits, each run under a time limit in its own copy).

Gate lessons: the commit hook refuses unless the whole working tree is staged (stash the rest). Two crates' examples are both named `bench`, so `target/release/examples/bench` is whichever was built last: copy it aside before comparing. New lints met: `tuple_array_conversions`, `many_single_char_names`, `manual_bit_width` (`.bit_width()`), `map_err_ignore` (use `.or(Err(..))`); a const fn cannot deref an `Arc`.

The thread went on to the type representation: `crates/gotypes`, PR 58, see gotypes.md.
