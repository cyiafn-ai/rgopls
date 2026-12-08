# crates/goregexp/src/tests

- `mod.rs` declares the test modules, and compiles a pattern once for each
  size of the backtracker's bit vector that the tests search with.
- `find.rs` is the `findTests` table of Go's `regexp/find_test.go`, checked
  through `is_match`, `find`, `captures`, `find_all` and `captures_all`, with
  each of those sizes.
- `syntax.rs` is which patterns compile: `goodRe` and `badRe` of
  `regexp/all_test.go`, and `invalidRegexps`, `onlyPerl`, `onlyPOSIX` and the
  patterns of the parse tables of `regexp/syntax/parse_test.go`. Each
  rejected pattern has the message Go 1.27 gives.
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
`&str`: four rows. The 22 rows that use `\p` or `\P` are kept in their own
list and must fail with `Code::UnsupportedUnicodeClass`.
