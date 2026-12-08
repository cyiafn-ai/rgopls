# crates/goregexp/src/parse

Pattern text to syntax tree: a port of the parser in Go's
`regexp/syntax/parse.go`, in the Perl mode that `regexp.Compile` uses.

- `mod.rs` is the parser's state, the loop over the pattern, `|`, `^`, `$`
  and `.`, and the backslash escapes that are not one character: `\b`,
  `\Q...\E` and the rest.
- `cursor.rs` is a position in the pattern, and the backslash escapes that
  stand for one character.
- `group.rs` is `(`, `)` and everything that starts with `(?`: flags, groups
  that do not capture, and named groups.
- `repeat.rs` is `*`, `+`, `?` and `{n,m}`, with Go's limit of 1,000 copies.
- `set.rs` is bracketed classes, and the escapes that name a class: `\d`
  and its kind, and Unicode classes such as `\pL` and `\p{Greek}`, whose
  tables come from `gounicode`.
- `tree.rs` builds nodes and holds the three things Go limits: the height
  of the tree, the size of its program, and the ranges of its classes.

Go parses with a stack of operators. This parser keeps a stack of open
groups instead, each with its finished alternatives and the pieces of the
one being read. A repetition operator applies to the last piece, and a
group with no piece before the operator is Go's "missing argument".

Every error carries the same text Go puts in it, because callers print it.
That is why the functions pass around offsets into the pattern: the text of
an error is a slice from where a construct began to where the cursor is.

The gate allows one `impl` block for each type. `Parser`'s is in `mod.rs`,
and the other files hold functions that take the parser, or only its
cursor when that is all they need.

Not ported: the rewriting that Go does while it parses (merging literals
into strings, factoring common prefixes out of alternatives, turning `a|b`
into `[ab]`). It changes the tree, not what the pattern matches.
