# crates/buildconstraint/src

- `lib.rs` is `Expr` with `and`, `eval`, `go_version`, `plus_build_lines`
  and its printed form, the errors, and `eval_as` with `Truth`: the
  constraint worked out in another logic than true and false, as
  gopls does with three values to tell a program of one file.
- `build.rs` is `Builder`, which the parsers add nodes to.
- `parse.rs` is `parse`, `is_go_build`, `is_plus_build` and the parser of
  a `//go:build` expression. `parse_start` is what Go's `Parse` returns
  beside an error: the expression before a token that cannot follow it.
  gofmt goes by it.
- `plus.rs` is the parser of a `// +build` line.
- `lines.rs` is what `plus_build_lines` and `go_version` compute.
- `tests.rs` compares with Go's answers.
- `seeds.tsv` is Go's answers for the seeds, recorded by `tools/gofixtures`
  in the crate's directory.

## Differences from go/build/constraint

- An `Expr` is a vector of nodes, each naming its operands by index, where
  Go has a tree of `TagExpr`, `NotExpr`, `AndExpr` and `OrExpr` values. gofmt
  joins the expressions of every `// +build` line of a file with `&&`, and
  a file can have 100,000 of them. Go's methods call themselves once for
  each level of that chain. Nothing here does: a child is always before
  its parent, so `eval` and `go_version` are one pass over the vector, and
  printing and `plus_build_lines` keep their own stacks.
- The parser of `//go:build` keeps the open parentheses in a vector for
  the same reason. With Go's method for each grammar rule, 999 nested
  parentheses took between 1.5 and 2 MiB of stack in a debug build. They
  take less than 64 KiB now, which a test pins.
- `plus_build_lines` does not build the expression that Go's `pushNot`
  returns. It reads each node as itself or as its negation, which gives
  the same operands.
- A line is bytes, because a Go string need not be UTF-8. A byte that is
  not UTF-8 is no part of a tag, as in Go.
- An expression can only be made by `parse` and joined by `and`. Go's
  exported node types let a caller build any tree.
