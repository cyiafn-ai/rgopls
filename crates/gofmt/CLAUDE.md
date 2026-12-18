# crates/gofmt

Go's `go/printer` and `go/format` at Go 1.27, with `ast.SortImports`: a
parsed file written as gofmt writes it, byte for byte. gopls formats with
`format.Source`, and every edit it makes to a file goes through the
printer.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` is the
  tree, `tabwriter` lines up the cells, `doccomment` rewrites doc
  comments, `buildconstraint` rewrites build lines, `gounicode` trims
  white space, `gosort` sorts imports as Go's sort does. `recorded` is for tests only: it reads the file of Go's
  answers. `stopwatch` is for the benchmark only.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what Go prints. It is
  its own Go module, and nothing in the gate builds it. `main.go` is the
  program and says what a record holds, `gen.go` makes the random texts,
  `imports.go` the random import blocks,
  `seeds.go` lists texts written by hand for what random texts do not
  reach, `sweeps.go` writes files that walk a size across each limit of
  the printer, and `found.go` lists the records that showed a deliberate
  mistake.
- `examples/` holds the benchmark, and `tools/gobench/` is the benchmark
  again for Go's `go/format` and `go/printer`.

## What is ported

`print_file` is `printer.Config.Fprint` for an `*ast.File`, with syntax
errors or without, and `source` is `format.Source`. Of the nodes of a
file printed alone, an expression is (`print_expr`, `print_bare`) and
so is a declaration without its doc comment (`print_decl`), a
type spec without its comments (`print_type_spec`) and a statement
(`print_stmt`), as gopls prints them. Not ported: another spec, a declaration that keeps
its doc, `printer.CommentedNode` of anything but an expression
(`print_commented`), the `SourcePos`
mode, which writes `//line` comments, and `ast.FileExports`, so no tree
here is incomplete. Whoever needs a node printed adds a root beside
`decls::file` in `src/printer`, and records Go's answers for such roots:
they are what shows the comments that `set_comment` gives a node.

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

About four of ten random texts do not parse: a line break in a random
place often ends a statement early. `format.Source` fails for them and
the answer of a `source` record is `error`. The printer prints the tree
that the parser makes of such a text, and a `print` record has what Go
prints for it.

## Deliberate mistakes

A change to the printer is proven by breaking it. A script outside the
repository makes a copy of the crate for every one-line mistake it knows
(a comparison turned around, a number one off, a call left out, one kind
of white space for another) and runs the tests on it. A mistake that the
seeds let pass is run on 100,000 recorded texts, and the shortest record
that shows it goes into `tools/gofixtures/found.go`.

The last of three rounds, on 2026-12-08: 2,296 mistakes, 32 of which do
not compile. 2,024 of the other 2,264 fail the tests of the gate, and
240 pass.

What passes is of a few kinds, and `src/printer/CLAUDE.md` names them
under "What no test shows". Before adding to one of them, look for a
text that tells the two apart: the rounds gave the 102 records of
`found.go` and most of `sweeps.go` and of the end of `seeds.go`. What
random texts miss is mostly a size that stands on a limit and a tree
with a syntax error.

## Benchmark

```sh
G=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)/src
F="$G/cmd/compile/internal/ssa/rewriteAMD64.go $G/net/http/server.go $G/go/parser/parser.go $G/sort/sort.go"
cargo run --release -p gofmt --example bench -- $F > /tmp/rust.tsv
(cd crates/gofmt/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . $F > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`crates/stopwatch` says how to read the lines. `format` is
`format.Source`: parse, sort the imports, print. `print` prints a tree
that is parsed already. The work of both is the bytes of the answer,
and the two programs print the same work.

Lowest medians of five runs in turn on 2026-12-08, in milliseconds, and
the megabytes by which the peak of the memory rose while the first file
was formatted once:

| case | here | Go |
| --- | --- | --- |
| `format/rewriteAMD64.go` (2.6 MB) | 73.6 | 162.4 |
| `print/rewriteAMD64.go` | 54.6 | 105.0 |
| `format/server.go` (139 KB) | 3.37 | 7.89 |
| `print/server.go` | 2.48 | 5.76 |
| `format/parser.go` (75 KB) | 2.13 | 5.45 |
| `print/parser.go` | 1.57 | 3.49 |
| `format/sort.go` (11 KB) | 0.167 | 0.405 |
| `print/sort.go` | 0.120 | 0.302 |
| `grown` | 13.1 | 47.0 |

The medians of the five runs lie within 10% of each other here and
within 15% for Go, but for one run of `print/server.go` that took half
as long again while the machine settled.

No one thing bounds the time. Counted with `valgrind --tool=callgrind`
on a program that prints `net/http/server.go` once, printing is 27.8
million instructions, and the largest function is 6% of them: the tab
writer as a whole is a tenth, rewriting the doc comments a seventh, and
the rest is the walk. It was 34.9 million before four changes. The
trimmer takes a run of text at a time and not a byte, the width of a
cell without multi-byte characters is its length, the tab writer counts
a cell between two escapes without searching it, and `gosyntax`'s
`extent::step`, which finds where a node starts and ends, is out of
line: inlined into its loop the compiler loaded the bounds of every
arena before the first step, 15% of printing. What is left to try: a
doc comment that needs no rewriting, which is most of them, is parsed
and printed again all the same.
