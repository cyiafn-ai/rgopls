# crates/gomodfile/src

- `lib.rs` declares the modules and exports `parse`, `format`, the tree,
  `File`, `WorkFile` and their directives, what the edits are asked
  with, and `is_directory_path`.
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
  their `parse`, the three other readings of a `File`, `parse_main`,
  `parse_lax` and `parse_main_lax`, the small types of their fields, the two texts Go
  makes of comments, the rationale and the deprecation, and the edits
  of a `File` as methods.
- `amend.rs` is the edits of a `File` that gopls makes: Go's
  `DropRequire`, `AddReplace`, `SetRequire` and `Cleanup`, with
  `SortBlocks` and `removeDups`, which `SetRequire` ends in.
- `edit.rs` is the edits of the tree under them: Go's `addLine`,
  `updateLine`, `markRemoved` and the `Cleanup` of the syntax, and
  `Moves`, which says where each line went.
- `sort.rs` is the order of the lines of a block: the three ways Go
  compares them.
- `collect.rs` reads the directives off the tree: Go's `parseToFile`,
  `ParseWork` and the two `add` methods as one, with a `Verb` and a `Kind`
  of file in place of two copies. `Kind::Lax` is the reading of
  `ParseLax`: a line or block with a verb it does not read is passed
  over, and a `go` line takes a version in the form of
  `lax_go_version`. `read` is Go's `Parse` or `ParseLax` without a
  version fixer, and `read_main` reads with the fixer of the `go`
  command as far as it asks no server (`Rules::fixer`): the versions
  of `require`, `exclude` and `replace` pass `fix_version`, and the
  `retract` directives are held to the module path.
- `replace.rs` is the two directives with a grammar: `replace` and the
  version interval of `retract`, which the lax reading passes over
  where it does not read. It also has what the `go` command
  adds for the file of a main module: `fix_version`, the command's
  version fixer as far as it asks no server, and `fix_retracts`, Go's
  `fixRetract` with that fixer. For a module of `gopkg.in` the fixer looks at what
  follows `-gopkgin-` in a version, a form from before modules
  (`looked_at`). `File::parse_main` is the way in, and
  `File::asks_about_retract` says where the fixer would ask one.
- `word.rs` reads one token as a value: Go's `parseString`,
  `parseVersion` in three `Form`s (as written, in full, through the
  fixer) and `MustQuote`, the forms of a `go` version and a
  toolchain name, the form of a `go` version that only the lax
  reading takes (`lax_go_version`, Go's `laxGoVersionRE`), and
  `is_directory_path`.
- `modpath.rs` is the three functions of Go's `x/mod/module` that the
  directives need: `CanonicalVersion`, the major version at the end of a
  module path, and `CheckPathMajor`. The crate exports `path_major`,
  which `golist` needs for Go's `module.CheckPath`.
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
gopls calls them: with no version fixer. `File::parse_lax` is Go's
`ParseLax`, the reading of the file of a dependency: `Kind::Lax` in
`collect.rs`. Fixers are not ported, because nothing in gopls uses
them, but for the two readings of the file of a main module that the
`go` command makes, `File::parse_main` and `File::parse_main_lax`.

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

## Edits

gopls makes three edits, each on a file it reads for the purpose and
prints at once: it drops a requirement, points a replacement elsewhere,
and sets the requirements to make one of them direct or indirect. These
are ported whole, and Go's other edits are not.

An edit appends: new text after the bytes, new tokens and comments
after the lists, and a node is pointed at the new range. What it
replaces stays in the lists, unused. That is why an edited tree is for
printing and not for keeping.

A node an edit makes is nowhere: its `Pos` prints as zeros, as in Go.
So is the line that `cleanup` makes of a block with one line left.

A `LineId` is a place, statement and line, not a pointer, so an edit
that moves lines must say where they went:

- Adding a line moves at most the lines of one block, or makes one line
  the first of a new block. `add_line` returns that as a `Shift`, and
  the edit applies it to the one list whose lines can be there.
- `cleanup`, `removeDups` and sorting rebuild the statements. Each
  returns `Moves`, a table from every old place to the new one, and
  `relocate` applies it to every list. A directive whose line is gone
  leaves its list there.

Where this differs from Go, on purpose:

- Go clears a removed directive and leaves it in its list until
  `Cleanup`. Here it leaves the list at once, so a directive always
  names a line with tokens. The line itself stays, empty, until
  `cleanup`, and a file printed before that shows it, as in Go. gopls
  prints after `SetRequire` without `Cleanup`.
- `set_require` returns `Conflict` for two versions of one path, where
  Go panics. gopls checks for that first.
- `set_require` adds new requirements in the order they are asked for.
  Go adds them in the order of a map. The printed file is the same,
  because the block they join is sorted afterwards, and the recorder
  checks that by asking Go four times.

Go's quirks that are kept:

- `AddReplace` with no replacement of the same path puts the new line
  at the end of the file, not in the last `replace` block. Its hint is
  a nil pointer in an interface, which `addLine` does not take for nil.
- `Cleanup` drops from the lists every directive with an empty path,
  key or version, such as `require "" v1.0.0`, though its line stays.
- `AddReplace` rewrites the line of a replacement that has a version
  when asked for every version, and leaves that version in the
  directive.
- `removeDups` drops every block with no lines, and `Cleanup` every
  block with one line that it can.
- `SetRequire` forgets a wanted requirement of the empty path when it
  removes any requirement: it clears the one it removes and then
  forgets the path it reads back from it.
- Setting the version of a line in a block takes away the one blank
  line before it.
