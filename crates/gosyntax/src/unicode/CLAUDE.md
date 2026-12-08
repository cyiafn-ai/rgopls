# crates/gosyntax/src/unicode

Character classes with exactly Go's membership, and UTF-8 decoding with Go's
treatment of invalid bytes.

- `mod.rs` holds the predicates `is_letter`, `is_digit`, `is_upper` and
  `is_print`, the range search under them, and `decode_first`.
- `letter.rs` is the table of `unicode.IsLetter` (category L).
- `digit.rs` is the table of `unicode.IsDigit` (category Nd).
- `upper.rs` is the table of `unicode.IsUpper` (category Lu).
- `print.rs` is the table of `strconv.IsPrint`, without the letters and
  digits that the two tables above already hold.

The standard library cannot stand in for these tables. `char::is_alphabetic`
accepts combining marks that Go rejects in identifiers, `char::is_numeric`
accepts fractions, and `char::is_uppercase` accepts letter numbers.

## The tables

Each table is a sorted list of inclusive ranges, flattened to `low, high`
pairs, in two halves: `BMP` in `u16` for code points below U+10000 and
`ASTRAL` in `u32` for the rest. One binary search serves every class. The four
tables take about 10 KiB.

The tables are generated, not written. A Go program asked each predicate about
every code point, with Go 1.27.0, which has Unicode 17.0.0. The printable
table uses plain ranges like the others, in place of the ranges and exception
lists of Go's `isprint.go`, so that one search fits all four. It leaves out
letters and digits because the duplicate check rejects the runs of ranges it
would share with the letter table.

To regenerate a table after a Go release changes Unicode, run the same loop
with the new Go and replace the numbers. Then update the counts in the test in
`mod.rs`, which counts the members of each class and sums their code points.
The generator is in the pull request that added this module.
