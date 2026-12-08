# crates/gosyntax/src

- `lib.rs` declares the modules.
- `token/` is `go/token`'s `Token`: the kinds of token, their text, their
  precedence, and keyword lookup.
- `scanner/` is `go/scanner`: source bytes to lexemes, with the line-start
  table, the errors and the line directives.
- `literal/` is the quoting half of `strconv`: `Unquote` and `Quote`.

Positions are byte offsets in `u32`. Go's `token.Pos` and `token.FileSet` are
not ported: a position here is relative to its own file.
