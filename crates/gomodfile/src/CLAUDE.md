# crates/gomodfile/src

- `lib.rs` declares the modules and exports `parse`, `format` and the
  tree.
- `tree.rs` is the tree: `FileSyntax` holds `Stmt`s, which are a
  `CommentBlock`, a `Line` or a `LineBlock` with its two `Paren`s. It also
  has the small types the nodes are made of: `Pos`, `Text`, `Run`,
  `Comment` and `Comments`, and `Position`, which is Go's.
- `lex.rs` is the lexer, Go's `readToken`.
- `parse.rs` is `parse`: the statements, and then the pass that gives each
  end-of-line comment to a node.
- `print.rs` is `format`, Go's `Format`.
- `fault.rs` is `ParseError`, which prints as Go's `modfile.Error` does.
- `tests/` holds the tests.

## Decisions

The tree is compact, because the first one held more memory than Go's:
see the table in `../CLAUDE.md`. A node owns nothing but the lines of a
block. Everything else is in three lists that the `FileSyntax` owns:

- the bytes of the file, which a `Text` is a range of,
- every token, line after line, which a line has a `Run` of,
- every comment, which a node has two `Run`s of: the whole-line comments
  in the order of the file, with the blank lines of blocks, and then the
  end-of-line comments in that order.

A line's tokens are next to each other because lines are parsed one at a
time, and so are the comments before a node. The end-of-line comments
that one node takes are next to each other too, so handing them out moves
nothing: each node gets a range.

Read a node's parts through the tree: `FileSyntax::text`, `tokens`,
`comments`. The tree has no lifetime, so it can be cached beside the file
it came from. The bytes need not be UTF-8: Go accepts any byte in an
identifier, and gopls must report the same error for such a file as Go.

A place is a `Pos`: a byte offset in 32 bits, or nowhere. gopls uses the
byte of a position everywhere except in a message, so the line and the
character are not stored. `FileSyntax::position` counts them from the
start of the file when a message needs them, and `ParseError` has them
already. The lexer keeps no line count either. A file of 4 GiB or more is
refused, which is the one place where the crate and Go differ.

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
  line, `x ( )`, takes the comment that follows it. "Spans lines" is read
  from the bytes: a line feed between the start and the end.
- A blank line inside a block is kept as an empty `Comment` at no
  position, which prints as all zeros, as in Go.

`format` trims a comment with Go's `strings.TrimSpace`, which is
`gounicode::trim_space`: a comment may end in a carriage return or a
no-break space.
