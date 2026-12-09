# crates/rgopls/src/golang

What gopls answers about the text of one Go file: its package
`internal/golang`, a question at a time. Nothing here knows a session,
a view or a package. No request of the server calls it yet: the
server has to find the file and its settings first, as gopls's
`Session.FileOf` does.

- `mod.rs` names the parts.
- `file.rs` is `File`, a Go file as an answer reads it, gopls's
  `parsego.File`: the text, the tree with its errors, and the places
  of the text as an editor names them.
- `folding.rs` is `ranges`, the folding ranges of a file: gopls's
  `golang.FoldingRange`.
- `tests.rs` compares `ranges` with gopls on the records of
  `folding.tsv`, and with `RGOPLS_FOLDING=FILE` on those that
  `record.sh folding` wrote. It has the unit test of `File`.
- `folding.tsv` is 86 Go files written by hand and 300 short files of
  gopls's source after random edits, each with what gopls folds in
  it. `record.sh seeds` writes it. A record is the text and two lines:
  the ranges for an editor that folds any text, and those for one
  that folds whole lines only. A range is
  `startLine:startCharacter-endLine:endCharacter`, with `c` after it
  for a comment and `i` for imports.

## What gopls does, and this copies

- A file with a syntax error has no ranges. gopls mends such a file
  for other answers and still gives none here.
- A range is the text between two brackets, from after the opening
  one up to the closing one: a block, the arguments of a call, the
  elements of a composite literal, a field list (parameters, results,
  type parameters, the fields of a struct, the methods of an
  interface) and a declaration in parentheses, whose kind is
  `imports` for imports. A clause of a `switch` or a `select` folds
  from after its colon to its end. A raw string folds whole, quotes
  and all. Brackets with nothing between them fold nothing.
- For an editor that folds whole lines only (`lineFoldingOnly`) the
  range between brackets ends where the line before the closing
  bracket ends, and a range on one line is left out. gopls still
  answers with characters.
- A group of comments on more than one line folds from the end of the
  first line of its first comment to the end of the group, with the
  kind `comment`.
- The ranges are sorted by where they start, with Go's sort, which is
  not stable. Two ranges start at one place where a raw string
  follows an opening bracket, a colon of a clause or the parenthesis
  of an import declaration. gopls's list has the comments first and
  then the nodes in the order of Go's `ast.Inspect`, and the answer
  has two such ranges in the order Go's sort leaves them in.
- gopls counts lines in the text alone (`PositionFor(pos, false)`):
  a `//line` comment changes nothing.
- Go takes the carriage returns out of the text of a comment, and
  `Comment.End` is the start plus the length of that text. gopls
  measures the first line of a comment in that text too. So a
  comment with carriage returns folds from and to places that are
  too early by as many bytes. An end of a line that has a carriage
  return before its line feed is named before the carriage return.

## Decisions

- `ranges` walks the tree from the file down and does not read the
  arenas of the tree: the parser leaves nodes there that no node
  holds, such as the call it first read `P(C)` as in
  `type T[P (C)] struct{}`.
- gopls's checks for a missing bracket, for brackets beside each
  other and for brackets on one line are not written out. Each of
  them ends in a range that is empty, or that ends before it starts,
  or in a place that is none, and `Span::placed` gives no range for
  those. Deliberate breaks showed the checks to change no answer.
- The sort is `gosort::sort_by_key`: Go's steps only where two ranges
  start at one place.
- `File::parse` makes its own table of line starts for the places.
  The server keeps one for every open file: give `File` a way to
  borrow that one when a request is wired.

## Differences from gopls

None that an answer shows.

## Proof

On 2026-12-09 all 30,386 records of `record.sh folding` agreed. In
20,994 of them gopls folds something, and the rest are mostly files
that an edit broke. The recorder calls gopls's own
`golang.FoldingRange` with a snapshot that can parse and nothing else
(`cache/rgopls_parse.go`). Of 42 deliberate breaks of `folding.rs` and
`file.rs` the tests of the gate catch all. A first round let 10 of 47
pass: five were the checks named above, one was the place of the file
one byte past its end, which has a unit test now, and one was a sort
that keeps equal elements in order. That one passed although 292 of
the 30,384 records of that day show it, because no seed had comments,
which make gopls's list start out of order, together with more than
twelve ranges of which two start at one place. Two seeds have that
now.

Speed is in `../../examples/CLAUDE.md`.
