# crates/gofmt/src/printer/tests

The printer against Go's own tests.

- `mod.rs` declares the files and holds what they share: where the
  vendored test data is, and `format`, which parses and prints a text
  within the time limit of the crate's tests.
- `files.rs` is Go's `TestFiles`: each input of the test data printed
  equals its golden file, and the golden file printed again stays the
  same where Go checks that. The two rows that Go prints with
  `ast.FileExports` are left out.
- `ported.rs` is the tests of `printer_test.go` that print the file of a
  source text. The others build or change a tree by hand
  (`TestBadNodes`, `TestFuncType`, `TestChanType`, `TestEmptyDecl`,
  `TestParenthesizedDecl`, `TestIssue11151`), print one node
  (`TestDeclLists`, `TestStmtLists`, `TestCommentedNode`, `TestX`,
  `TestIssue32854`), use the `SourcePos` mode (`TestSourcePos`,
  `TestIssue5945`, `TestSourcePosNewline`), read Go's own `printer.go`
  (`TestBaseIndent`) or test a writer that fails (`TestWriteErrors`).
  Their source texts are in the seeds all the same, printed as files.
- `deep.rs` prints trees that nest deeper than a thread's stack allows
  with plain recursion.
