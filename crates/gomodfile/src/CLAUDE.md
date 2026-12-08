# crates/gomodfile/src

- `lib.rs` declares the modules and exports `parse`, `format`, the tree,
  `File`, `WorkFile` and their directives, and `is_directory_path`.
- `tree.rs` is the tree: `FileSyntax` holds `Stmt`s, which are a
  `CommentBlock`, a `Line` or a `LineBlock` with its two `Paren`s. It also
  has the small types the nodes are made of: `Pos`, `Text`, `Run`,
  `Comment` and `Comments`, `Position`, which is Go's, and `LineId`, which
  names the line a directive was read from.
- `lex.rs` is the lexer, Go's `readToken`.
- `parse.rs` is `parse`: the statements, and then the pass that gives each
  end-of-line comment to a node.
- `print.rs` is `format`, Go's `Format`.
- `fault.rs` is `ParseError`, which prints as Go's `modfile.Error` does,
  and `ParseErrors`, Go's `ErrorList`.
- `rule.rs` is the directives as values: `File` and `WorkFile` with
  their `parse`, the small types of their fields, and the two texts Go
  makes of comments, the rationale and the deprecation.
- `collect.rs` reads the directives off the tree: Go's `parseToFile`,
  `ParseWork` and the two `add` methods as one, with a `Verb` and a `Kind`
  of file in place of two copies.
- `replace.rs` is the two directives with a grammar: `replace` and the
  version interval of `retract`.
- `word.rs` reads one token as a value: Go's `parseString`,
  `parseVersion` and `MustQuote`, the forms of a `go` version and a
  toolchain name, and `is_directory_path`.
- `modpath.rs` is the three functions of Go's `x/mod/module` that the
  directives need: `CanonicalVersion`, the major version at the end of a
  module path, and `CheckPathMajor`.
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

## Directives

`File::parse` and `WorkFile::parse` are Go's `Parse` and `ParseWork` as
gopls calls them: with no version fixer, and never lax. Lax mode and
fixers are not ported, because nothing in gopls uses them.

A directive holds `Text`s and a `LineId`, not strings and a pointer: 28
bytes for a requirement. Read a value with `FileSyntax::text` of the
file's tree. A value is bytes, as in Go, where a path may hold any byte.

Go rewrites tokens while it reads directives, and `format` shows it: a
path loses quotes it does not need, a version is completed. Here a token
is a `Text`, so a rewrite points the token somewhere else. Mostly that is
a part of the old token, such as the inside of the quotes, and costs
nothing. A value that is not in the file, such as `v1.2.0` for `v1.2`, is
added after the file in the tree's bytes. Positions are not disturbed,
because a `Pos` is always inside the file itself.

Go's quirks are kept, because the comparison is exact:

- A `retract` version is not checked or completed, and its token becomes
  the bare value even when that needs quotes.
- A `module` line with no path still counts, so a second one is
  "repeated".
- A wrong `go` line does not count, so a second one is read.
- The message for a bad version carries the verb and the path inside it.
  The message for a version with the wrong major has them outside. gopls
  shows the inside only, which is `ParseError::message`.
- `module.Deprecated` and `Retract.Rationale` are not stored. `File`
  works them out from the comments when asked.

A message that names a token with bytes that are not UTF-8 has U+FFFD for
each such byte, which is what gopls sends, since Go's JSON encoder does
that to the message.
