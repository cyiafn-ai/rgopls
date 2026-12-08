# crates/goregexp/src/tests

- `mod.rs` declares the test modules, and compiles a pattern once for each
  size of the backtracker's bit vector that the tests search with.
- `find.rs` is the `findTests` table of Go's `regexp/find_test.go`, checked
  through `is_match`, `find`, `captures`, `find_all` and `captures_all`, with
  each of those sizes. A second table has patterns with Unicode classes,
  among them the ones gopls uses, with the offsets Go 1.27 reports.
- `syntax.rs` is which patterns compile: `goodRe` and `badRe` of
  `regexp/all_test.go`, and `invalidRegexps`, `onlyPerl`, `onlyPOSIX` and the
  patterns of the parse tables of `regexp/syntax/parse_test.go`. Each
  rejected pattern has the message Go 1.27 gives.
- `unicode.rs` is the Unicode classes: the rows of the parse tables that
  use `\p` or `\P` with the class Go parses each to, the errors Go 1.27
  gives for a bad name, and Go's limit on class ranges.
- `replace.rs` is `replaceTests`, `metaTests` and `subexpCases` of
  `regexp/all_test.go`, and a table for replacement templates.
- `corpus.rs` compiles every pattern in the vendored gopls marker tests.
- `fixtures.rs` compares the crate with a file of Go's answers, with each
  of those sizes. See `../../CLAUDE.md` for how to make the file.

A test of matching goes through every size, because the default sends a
short haystack to the backtracker alone: size 0 is the Pike VM alone, and
64 and 512 bits make a search pass from one matcher to the other.

The tables were converted from the Go sources by a script, which wrote each
row as a call to a small `const fn`, so that a row stays on one line. Rows
that are not UTF-8 are left out of `syntax.rs`, because a pattern is a
`&str`: four rows. The rows that use `\p` or `\P` are in `unicode.rs`.
