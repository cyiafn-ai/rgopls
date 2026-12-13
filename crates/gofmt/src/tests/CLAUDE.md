# crates/gofmt/src/tests

The crate against Go: `format.Source` and the printer in several modes.

- `mod.rs` answers the records of `tools/gofixtures` in the crate's
  directory: for the seeds in `seeds.tsv` on every run, and for the file
  named by `GOFMT_FIXTURES` when that is set. A `print` record is
  answered for a text with syntax errors too: the parser makes a tree of
  any text, and Go prints it. A `types` record is the type of every
  field of the text, each printed alone with `print_expr`, with its
  place, and a `bare` record the same with `print_bare`: only the fields the file holds, because the parser keeps
  nodes that it made and gave up. A `decls` record is every
  declaration of the file printed alone with `print_decl`, without
  its doc comment, with its place, and a `specs` record every type
  spec, in the order of Go's `ast.Inspect`, printed alone with
  `print_type_spec`, without its comments. `limited` is the time limit that every
  test of the crate formats under: a deliberate mistake in the import
  sorter or the printer can loop forever, and then the test must fail.
- `seeds.tsv` is Go's answer for each seed. The tool writes it. Never
  edit it by hand.
- `ported.rs` is the tests of Go's `format_test.go` that format a source
  text: `TestSource` and `TestPartial`. `TestNode` and
  `TestNodeNoModify` format a tree through `format.Node`, which is not
  ported.
