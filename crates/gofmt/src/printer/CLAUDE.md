# crates/gofmt/src/printer

Go's `go/printer` for a file. The gate allows one `impl` block for a
type in a crate, so a method of Go's `printer` is a function here that
takes the `Printer` first and has Go's name in snake case.

- `mod.rs` is the `Printer`, its positions and line marks, the comments
  it reads, and `attempt`, which prints a file: the walk, the build
  lines, the tab writer and the trimmer.
- `deep.rs` is `print_file` and `print`, which give `attempt` a stack:
  see "Deep trees" below.
- `decls.rs` is the file and its declarations, `stmts.rs` the simple
  statements and blocks, `control.rs` the statements with a block.
- `exprs.rs` is `expr1`, which every expression goes through, and the
  short expressions and types. `binary.rs` is binary expressions and
  where their blanks go, `calls.rs` selectors, calls, indexes, slices
  and composite literals, `params.rs` parameter lists and signatures,
  `fields.rs` the fields of structs and interfaces.
- `lists.rs` is `expr_list` and `linebreak`: where a list breaks and
  when its lines stop lining up.
- `size.rs` is `node_size`, which prints a node alone to see whether it
  fits on a line, and the body of a function on one line.
- `items.rs` is Go's `print` for a token, a name, a literal and white
  space. `space.rs` holds the white space that is not written yet,
  `output.rs` writes bytes and keeps the positions.
- `comments.rs` finds the comments that are due and puts them between
  the pending white space and the next token. `prefix.rs` writes the
  white space before a comment and the comment, `strip.rs` takes the
  shared indentation off the lines of a `/* */` comment, `doc.rs`
  rewrites a doc comment in the standard form.
- `gobuild.rs` puts the `//go:build` and `// +build` lines in order.
- `numbers.rs` normalizes number literals and cleans import paths.
- `trim.rs` is the trimmer, the last step.
- `tests/` holds the tests.

## Positions

A `Position` has a signed offset and column: `format.Source` prints a
list of statements with an indentation of -1, and Go then moves both
back by one. `pos_for` gives no position for an offset past the source,
as Go's file set knows no file there.

Go's printer writes the line of the next token through a pointer
(`recordLine`) and reads it later (`linesFrom`). A `LineMark` is that
variable: `record_line` gives it a slot of `lines_seen`, the next token
fills the slot, and `settle` moves the line into the mark. A mark whose
token never came keeps the line it had, as in Go.

## Comments

The comments are the groups of the file in source order, or after
`ast.SortImports` the groups and slashes that `Sorted` gives: every
position of a comment goes through `Printer::slash`. For a file without
comments Go's list is nil and `useNodeComments` is on. Here that is
`Comments::Node`, which the printer inside `node_size` also has.

## Deep trees

The printer calls itself for each level of the tree, and a tree from the
parser can be 100,000 levels deep. `expr1` and `stmt`, which every such
call goes through, ask `Stack::is_spent` first: it measures how far the
stack has grown by the address of a local variable. Past the budget the
node is left out and so is everything after it. `print` first tries
with `SHALLOW_STACK` on the caller's stack. If that is spent it counts
the depth of the tree and prints again on a scoped thread whose stack
is `STACK_BASE` plus `STACK_PER_LEVEL` for each level. `TooDeep` is the
answer only if the system gives no such thread.

Two things that Go does by recursion are loops, because real files have
them thousands deep (the tables of `x/text` are sums of strings): the
left operands of a chain of binary expressions in `binary_expr`, and
`walk_binary`. `binary_expr` also keeps what `walkBinary` found below
it, where Go walks the rest of the chain again at each operator. A sum
of 4,000 terms takes 1.4 ms here and 134 ms in gofmt.

Measured on 2026-12-08 with a temporary probe that kept the farthest
address `is_spent` saw: in a debug build the worst nesting takes 2,720
bytes for a level of the tree (a composite literal of several lines in
another) and a function literal in a function literal, which is four
levels, 3,665. `STACK_PER_LEVEL` is 8 KiB. Over the 8,078 files of the
Go 1.27 source tree the most is 33 KiB (14 KiB in a release build),
except for one generated test file at 216 KiB (54 KiB), so real code
stays on the caller's stack. Measure again after a change that adds
locals to a function between `expr1` and the next `expr1`.

Nesting is quadratic where Go's is: `node_size` prints the whole node to
measure it, at each level. 4,000 function literals in one another take
6.4 s here and 120 s in gofmt.

## Differences from go/printer

- Only a file is printed, in the modes `RawFormat`, `TabIndent`,
  `UseSpaces` and gofmt's number normalization. `SourcePos` is not
  ported.
- `node_size` keeps its sizes in a map that moves into the printer
  inside and back. That printer does not run the trimmer or the build
  lines: without a line break the size is the bytes without the escapes
  and the blanks and tabs at the end, and a `//` comment, which the
  build lines are, always brings a line break.
- `expr_list` does not measure an element where the tokens around the
  list are unknown. Go measures and drops the answer. A node is only
  ever measured for one limit, so the order of the questions does not
  change an answer.
- `gobuild.rs` goes by `buildconstraint::parse_start` for the one
  `//go:build` line: Go ignores the error of `constraint.Parse` there
  and uses the expression it returns beside it.
- Go's code for trees that the parser does not make is not here: every
  `isIncomplete` path (only `ast.FileExports` sets it), parentheses
  around a binary expression of a lower precedence than its place, a
  blank after a `range` without variables, the check of `p.pos` in
  `selectorExpr`, the type name that Go keeps for interface fields and
  never sets, `identListSize` beyond whether it is zero, `sep` being
  `ignore` in `funcBody`, and the file name in `writeCommentPrefix`.
