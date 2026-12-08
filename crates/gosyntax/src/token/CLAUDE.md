# crates/gosyntax/src/token

- `mod.rs` is the whole module: the `Token` enum, its methods, and the free
  functions `lookup`, `is_exported`, `is_keyword` and `is_identifier`. Its
  tests are upstream's `token_test.go` and tables for what upstream leaves
  untested.

`Token` keeps `go/token`'s order, with `Tilde` last. The class tests
(`is_literal`, `is_operator`, `is_keyword`) are range checks on that order, so
a new variant must go inside the range of its class.

One macro call lists every variant with its text. The macro exists because the
gate allows neither a cast from the enum to an index nor a function as long as
a `match` over all variants.

`lookup` picks the one keyword that has the length and first two bytes of the
identifier, then compares once. No keyword pair shares all three, which the
keyword test checks by looking every keyword up.

`is_exported` and `is_identifier` use Go's letter, digit and upper case
classes from the `gounicode` crate, not the standard library's.
