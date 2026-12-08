# crates/expect/src

- `lib.rs` is `parse`: the comments of a file, then the notes of each.
- `note.rs` is the result: `Note`, its `Arg` values and `Named` arguments.
- `fault.rs` is `ParseError`.
- `extract.rs` finds the comments, by the extension of the file name, and
  the note text inside a comment (Go's `getAdjustedNote`).
- `tokens.rs` reads a note comment as Go's `text/scanner` does, on top of
  the Go scanner of `gosyntax`.
- `grammar.rs` is the note grammar: Go's `parseComment`, `parseNote`,
  `parseArgumentList` and `parseArgument`.
- `tests.rs` holds the tests: a table of Go's answers, the count of notes in
  the vendored marker tests, and the comparison with the Go program.

## What the code alone does not show

- A note's `pos` is what Go reports and not where the name is. Go adds the
  offset of the token inside the note text to the offset of the comment's
  `@`, which is one byte short. The marker runner uses the position only as
  "the line of the note" and as the right edge of a search, so keep it.
- A `.go` file with a bad package clause has no notes, and neither has one
  whose first tokens the scanner cannot read. Go takes comments from the
  syntax tree, and its parser returns an empty tree for such a file.
  `has_package_clause` in `extract.rs` reproduces when that happens.
- In `go.mod` and `go.work` only the comments before and after a top-level
  statement count. A note inside a `require ( ... )` block is not read.
- Go's `text/scanner` makes a token of every line end. The Go scanner does
  not, so `tokens.rs` scans with comments kept and looks for a line end in
  the gap before each lexeme. It ignores the semicolons the Go scanner
  inserts.
