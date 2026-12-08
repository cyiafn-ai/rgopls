# crates/gofmt/src/tests

The crate against Go: `format.Source`, the printer in several modes,
and the sort.

- `mod.rs` answers the records of `tools/gofixtures` in the crate's
  directory: for the seeds in `seeds.tsv` on every run, and for the file
  named by `GOFMT_FIXTURES` when that is set.
- `seeds.tsv` is Go's answer for each seed. The tool writes it. Never
  edit it by hand.
- `ported.rs` is the tests of Go's `format_test.go` that format a source
  text: `TestSource` and `TestPartial`. `TestNode` and
  `TestNodeNoModify` format a tree through `format.Node`, which is not
  ported.
