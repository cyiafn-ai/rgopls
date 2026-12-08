# crates/gomodfile/src

- `lib.rs` declares the modules and exports `parse`, `format` and the
  tree.
- `tree.rs` is the tree: `FileSyntax` holds `Stmt`s, which are a
  `CommentBlock`, a `Line` or a `LineBlock` with its two `Paren`s. Each
  node has `Comments` and `Position`s.
- `lex.rs` is the lexer, Go's `readToken`.
- `parse.rs` is `parse`: the statements, and then the pass that gives each
  end-of-line comment to a node.
- `print.rs` is `format`, Go's `Format`.
- `fault.rs` is `ParseError`, which prints as Go's `modfile.Error` does.
- `tests/` holds the tests.

## Decisions

A token or comment is a `Text`: a range of the bytes that the
`FileSyntax` owns, a copy of the input. The tree has no lifetime, so it
can be cached beside the file it came from, and a file costs one buffer
and no allocation per token. Read a `Text` with `FileSyntax::text`. The
bytes need not be UTF-8: Go accepts any byte in an identifier, and gopls
must report the same error for such a file as Go does.

A `Position` has the line and the character in the line as well as the
byte, as in Go. gopls uses the byte, and the other two only appear in
error messages, but they cost nothing to keep while lexing and the
comparison with Go checks all three.

The parser follows `read.go` statement by statement, quirks included,
because the comparison with Go is exact:

- The lexer holds one token ahead, so an error from the parser is
  reported at the end of the token after the one that is wrong.
- A `(` starts a block only when it ends its line, or when `)` follows
  it and ends the line. Elsewhere it is a token.
- Only end-of-line comments are handed out after parsing. Whole-line
  comments are tokens, and the parser puts them on the next statement,
  the next line of a block, the `)`, or in a `CommentBlock`. Go's code for
  handing out whole-line comments after parsing never runs, and is not
  ported.
- A line that spans two lines, which a string with a backslash before
  its line ending makes, takes no end-of-line comment. A block on one
  line, `x ( )`, takes the comment that follows it.
- A blank line inside a block is kept as an empty `Comment` at the zero
  position.

`format` trims a comment with Go's `strings.TrimSpace`, which is
`gounicode::trim_space`: a comment may end in a carriage return or a
no-break space.
