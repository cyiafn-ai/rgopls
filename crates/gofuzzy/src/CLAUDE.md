# crates/gofuzzy/src

- `lib.rs` says what the crate is and exports the matchers.
- `roles.rs` is `RuneRoles` of `input.go`: the role of each byte of a
  text in its words. Every byte outside ASCII counts as lower case there,
  as in Go.
- `matcher.rs` is `matcher.go`: `Matcher`, its table of scores, the
  ranges it matched, and `best_match`. A pattern is cut at 63 bytes and a
  candidate at 127, and both are bytes, not characters.
- `symbol.rs` is `symbol.go`: `SymbolMatcher`. It keeps its buffers
  between symbols as Go does, so a symbol with no runes reads what the one
  before left. Its start offset counts runes, not bytes, as Go's does
  whatever its comment says.
- `tests.rs` compares all three with Go's answers.
- `fuzzed.tsv` is Go's answers for the seeds.
