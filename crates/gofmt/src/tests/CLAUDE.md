# crates/gofmt/src/tests

The crate against Go: `format.Source`, the printer in several modes,
and the sort.

- `mod.rs` answers the records of `tools/gofixtures` in the crate's
  directory: for the seeds in `seeds.tsv` on every run, and for the file
  named by `GOFMT_FIXTURES` when that is set. A `print` record is
  answered for a text with syntax errors too: the parser makes a tree of
  any text, and Go prints it. `limited` is the time limit that every
  test of the crate formats under: a deliberate mistake in the sort or
  the printer can loop forever, and then the test must fail.
- `seeds.tsv` is Go's answer for each seed. The tool writes it. Never
  edit it by hand.
- `ported.rs` is the tests of Go's `format_test.go` that format a source
  text: `TestSource` and `TestPartial`. `TestNode` and
  `TestNodeNoModify` format a tree through `format.Node`, which is not
  ported.
