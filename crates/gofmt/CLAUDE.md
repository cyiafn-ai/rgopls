# crates/gofmt

Go's `go/printer` and `go/format` at Go 1.27, with `ast.SortImports`: a
parsed file written as gofmt writes it, byte for byte. gopls formats with
`format.Source`, and every edit it makes to a file goes through the
printer.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` is the
  tree, `tabwriter` lines up the cells, `doccomment` rewrites doc
  comments, `buildconstraint` rewrites build lines, `gounicode` trims
  white space. `recorded` is for tests only: it reads the file of Go's
  answers.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what Go prints. It is
  its own Go module, and nothing in the gate builds it. `main.go` is the
  program and says what a record holds, `gen.go` makes the random texts,
  `sort.go` the lists for the sort and the random import blocks, and
  `seeds.go` lists the texts that were added for a deliberate mistake.

## What is ported

`print_file` is `printer.Config.Fprint` for an `*ast.File`, and `source`
is `format.Source`. Not ported: printing one node of a file (an
expression, a statement, a declaration, `printer.CommentedNode`), which
`format.Node` offers, the `SourcePos` mode, which writes `//line`
comments, and `ast.FileExports`, so no tree here is incomplete. Whoever
needs a node printed adds a root beside `decls::file` in `src/printer`.

## Checking against Go

The gate compares with Go's answers from `src/tests/seeds.tsv`, without
needing Go. After a change, compare on random texts and on the standard
library too:

```sh
cd crates/gofmt/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . > /tmp/gofmt.tsv
GOTOOLCHAIN=go1.27.0 go run . -std > /tmp/gofmt-std.tsv
cd ../../../..
GOFMT_FIXTURES=/tmp/gofmt.tsv cargo test --release -p gofmt fixtures
GOFMT_FIXTURES=/tmp/gofmt-std.tsv cargo test --release -p gofmt fixtures
```

`-n` sets how many texts and `-seed` picks others. `RECORDED_SHORTEST`
names a file that gets the shortest record that differs. To record
`src/tests/seeds.tsv` again after adding a seed to `seeds.go`, run the
tool with `-seeds`. Run it from its directory: it finds the copy of Go's
tests by a relative path. The 500 random texts at the end of the seeds
start from the declarations of Go's testdata alone, so a new seed leaves
them as they are.

About four of ten random texts do not parse, and their answer is
`error`: a line break in a random place often ends a statement early.
