# crates/gomodfile/src/tests

- `mod.rs` declares the test modules and has `dump`, which writes
  everything the syntax half makes of a text in the form that
  `../../tools/gofixtures` writes for Go, and `compare`, which checks a
  file of such records.
- `golden.rs` is Go's `TestPrintGolden`, `TestPrintParse` and
  `TestWorkPrintParse`, on the files in `third_party/xmod`.
- `shapes.rs` is Go's `TestParsePunctuation` and `TestComments`, a table
  of texts that are not files with the error Go 1.27 gives for each, and
  a table of odd texts with the whole answer of Go 1.27, copied from the
  file that `fixtures.rs` reads.
- `corpus.rs` parses and prints the 325 `go.mod` and `go.work` files of
  the vendored gopls marker tests, and reads their directives: 321 are
  sound and four are diffs, as Go says.
- `fixtures.rs` compares the syntax half with a file of Go's answers. See
  `../../CLAUDE.md` for how to make the file.
- `directives.rs` is Go's `TestParseVersions`, `TestRetractRationale` and
  `TestModuleDeprecated`, and a table of what the `go` command of Go
  1.27 says of the `retract` directives of a main module, taken from
  the recorded answers of `crates/golist`.
- `rules.rs` has the `dump` of the directives: the three parts of the
  answer, the text as a `go.mod` file, as a `go.work` file and as the
  `go.mod` file of a dependency, which is `File::parse_lax`. It compares with
  `rules.tsv` in the gate, and with a file of 120,000 answers when
  `GOMODFILE_RULES` names one.
- `rules.tsv` is Go's answers for the 244 seeds of
  `../../tools/gofixtures`: every directive in its good and bad forms.
  It is written by that program with `-rules -seeds`, never by hand.
- `edits.rs` is Go's `TestSetRequire` and `TestSortBlocks`, and has the
  `dump` of a file after an edit: every directive with the tokens of
  its line, the tree and the formatted file. It compares with
  `edits.tsv` in the gate, and with a file of 120,000 answers when
  `GOMODFILE_EDITS` names one.
- `edits.tsv` is Go's answers for the seeds of `../../tools/gofixtures
  -edits`: 35 files, each with one edit of each kind and two or three
  edits one after another, and the 12 questions of `editCases`. It is
  written by that program with `-edits -seeds`, never by hand.

A golden file is what Go prints after it read the directives, which
rewrites tokens, so `golden.rs` reads the directives too. Three files
have directives Go refuses, and their golden files are the tree alone.

When a deliberate break in the code passes the gate, add a seed to
`ruleSeeds`, or a question to `editCases`, in the Go program that shows
the difference, and write `rules.tsv` or `edits.tsv` again. The answers
must come from Go. The edits of a seed are made up from its text alone,
so a new seed leaves the records of the others as they were.
