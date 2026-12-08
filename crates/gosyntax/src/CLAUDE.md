# crates/gosyntax/src

- `lib.rs` declares the modules.
- `token/` is `go/token`'s `Token`: the kinds of token, their text, their
  precedence, and keyword lookup.
- `scanner/` is `go/scanner`: source bytes to lexemes, with the line-start
  table, the errors and the line directives.
- `literal/` is the quoting half of `strconv`: `Unquote` and `Quote`.
- `ast/` is the node types of `go/ast`, stored in arenas.
- `parser/` is `go/parser`: source bytes to a syntax tree and its errors.

Positions are byte offsets in `u32`. The tree's `Pos` is the offset plus one,
as `go/token`'s `Pos` is in a file of base 1, with zero for no position.
`token.FileSet` is not ported: a position here is relative to its own file.
