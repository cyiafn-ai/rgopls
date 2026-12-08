# crates/gobuild/src/constraint

`go/build/constraint`: build constraint lines as an expression tree.
gopls needs it beyond file matching: `gofmt` keeps `// +build` lines in
step with the `//go:build` line through `plus_build_lines`, and the Go
version of a file comes from `go_version`.

- `mod.rs` has `Expr` with its evaluation and its printing, the error
  `Invalid`, and `parse`, which tells the two kinds of line apart.
- `lex.rs` parses the expression of a `//go:build` line.
- `plus.rs` reads the clauses of a `// +build` line and writes an
  expression as such lines.
- `version.rs` is `go_version`.

## Invariants

- The `//go:build` parser has no recursion, unlike Go's. It keeps the
  open parentheses in a list. Go allows a thousand operands, so a
  thousand nested parentheses, and four calls for each overflowed the
  stack of a test thread. It finds the same mistake at the same offset
  as Go: the recorder's deepest seeds are in the gate.
- The tree is still walked by recursion, to print, evaluate and drop it.
  Its depth is at most the thousand operands, and that needs less than
  600 kB of stack in a debug build.
- A mistake is `Syntax` plus the text it is about, not one variant with
  text and others without: the gate's limit on the difference in size
  between variants forbids that.
