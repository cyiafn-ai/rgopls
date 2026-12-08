# crates/gosyntax/src/scanner/tests

The tests of upstream's `scanner_test.go`, as tables, and one test over real
files.

- `mod.rs` declares the files and holds the helpers they share.
- `tokens.rs` is `TestScan` (every token with its position, class and text),
  `TestStripCR`, `TestScannerEnd`, and the three tests of scanner reuse.
- `semicolons.rs` is `TestSemicolons`.
- `directives.rs` is `TestLineDirectives`, `TestInvalidLineDirectives` and
  the scanning half of `TestStdErrorHandler`.
- `errors.rs` is `TestScanErrors`, `TestUTF16`, `TestIssue10213` and
  `TestIssue28112`, and a test of its own that errors stay in the order of
  their report.
- `numbers.rs` is `TestNumbers`.
- `corpus.rs` scans the 1848 Go files of the vendored marker tests and checks
  that the scanner ends, that lexemes are in order and in bounds, and that
  every byte is in a lexeme or is white space.

Upstream scans most tables without semicolon insertion. These tests scan with
it and expect the inserted semicolons.

Upstream's line directive tables give positions after `go/token` has applied
the directives. `directives.rs` applies them in a test helper, so the tables
are upstream's rows unchanged.

Keep each table in a `const` outside the test function. The duplicate check
compares function bodies, and two tests that differ only in their rows count
as twins.
