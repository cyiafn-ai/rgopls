# crates/gomodfile/src/tests

- `mod.rs` declares the test modules and has `dump`, which writes
  everything the crate makes of a text in the form that
  `../../tools/gofixtures` writes for Go.
- `golden.rs` is Go's `TestPrintGolden` and the syntax half of
  `TestPrintParse`, on the files in `third_party/xmod`.
- `shapes.rs` is Go's `TestParsePunctuation` and `TestComments`, a table
  of texts that are not files with the error Go 1.27 gives for each, and
  a table of odd texts with the whole answer of Go 1.27, copied from the
  file that `fixtures.rs` reads.
- `corpus.rs` parses and prints the 325 `go.mod` and `go.work` files of
  the vendored gopls marker tests.
- `fixtures.rs` compares the crate with a file of Go's answers. See
  `../../CLAUDE.md` for how to make the file.

Most golden files were printed by Go after it read the directives, and
that step takes the quotes off a string that does not need them. The tree
alone keeps them, so `golden.rs` compares those files without quotes. The
exact output of the tree alone is checked by `fixtures.rs`, which has
every one of these files among its texts.
