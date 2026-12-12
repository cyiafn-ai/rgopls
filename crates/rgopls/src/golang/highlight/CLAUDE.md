# crates/rgopls/src/golang/highlight

The highlights for a selection in a Go file: gopls's
`golang.Highlight` (`internal/golang/highlight.go`) once it has the
package of the file. `of` takes the file, what `gocheck` found in it
and the store of its types, and gives the highlighted ranges in the
order of the text, each as text, a read or a write.

- `mod.rs` is `of`, `Highlight`, `Kind` and `Unlit`, the walk from
  the selection to its innermost node (`find::innermost`) and gopls's
  `highlightPath`, which decides by the kind of that node; and the
  highlights of an import: the import and every use of its name.
- `ident.rs` is `highlightIdentifier`: every identifier of the file
  with the same name and the same object, as a write where it is
  declared, assigned, sent to, counted up or a key of a struct
  literal, else as a read, and as text where it is no variable.
- `flow.rs` is the control flow: `highlightFuncControlFlow` (the
  `func`, the results and every `return` of the function around the
  selection, or one result by its place), `highlightLoopControlFlow`,
  `highlightSwitchFlow`, the rules for `break` and `continue`, and
  `highlightLabeledFlow`.
- `printf.rs` is `highlightPrintf`: in a call of a variadic function
  with a string literal before the variadic arguments, each directive
  of the format as a write and the argument it formats as a read, and
  `place`, Go's `astutil.PosInStringLiteral`.
- `tests.rs` compares `of` with gopls on the records of
  `../highlight.tsv`, and with `RGOPLS_HIGHLIGHT=FILE` on those that
  `record.sh highlight` wrote. It checks each text as the recorder
  does: one file, package `p` at Go 1.27, no package to import. A
  text that `gocheck` declines has no answer
  (`recorded::compare_partial`): 22 of the seeds, with type
  parameters, and the test fails when there are more.

## What gopls does, and this copies

- The result is a Go map from range to kind, in which the first kind
  given to a range stays (`Marks`). gopls answers in the order of the
  map; `of` sorts by range.
- Every call around the selection is looked at, the innermost first,
  before the node itself. So a name in the arguments of a format call
  is a read from the pairing, and the walk over the names finds its
  range taken.
- Two identifiers without an object are the same when their names
  are: gopls compares `ObjectOf`, which is nil for both. In a file
  the checker left out, or in a broken one, a name highlights every
  identifier of that name.
- A selection in a `return`, a `func` keyword or a result highlights
  the exits of the function. In a result with a place it highlights
  the result of that place in every `return` and in the signature;
  a `return` of one call for several results has no places.
- `break` and `continue` find their statement by the label, or else
  the innermost loop, switch or select around them, as Go does.
- The format is read as Go's `fmt` reads it. A directive whose index
  is malformed ends the pairing for the whole call. A `*` is a part
  of its own with its argument, and then the verb keeps only itself.
  A second pass highlights every directive of the argument that was
  highlighted last, as in `%[1]d %[1]x`.
- At the end of a directive an empty selection belongs to what comes
  next, and a selection that is not empty may end there.
- gopls finds a byte of the format in the file by reading the
  literal with `strconv.UnquoteChar`, a raw string too. In a raw
  string a backslash with an escape of Go after it counts as one
  byte of the value, and one with no such escape ends the walk a
  byte further on, so the highlighted part of such a format is not
  the directive. A raw string that had carriage returns counts one
  more byte at each line end. `\x80` counts as two bytes of the
  value. `place` does the same.

## Proof

On 2026-12-12 `of` agreed with gopls on all 146,336 selections of the
3,471 files of `record.sh highlight` that `gocheck` checks; it
declines 166 files, with type parameters. The recorder calls gopls's
own `highlightPath` (`tools/gofixtures/golang/rgopls_highlight.go`)
with a file it parsed with gopls's `parsego` and checked with
`go/types`. The sessions of `../../serve/tests/highlit.tsv` compare
whole requests. Of the 5,022 sessions of `record.sh highlit`,
recorded on a machine that did nothing else, 4,680 are equal; in 301
a gopls analyzer speaks, in 39 a syntax error below a `//line`
comment leaves the package unchecked, and 2 have diagnostics that
gopls orders by chance. A recording beside a build had three more,
which gopls did not repeat.

A round of 195 deliberate breaks of this directory, `golang::find`,
`golang::fmtstr` and the request in `serve::highlight` left 175 caught by
the seeds, after a ninth seed file and two sessions were written for
what only the large file caught or nothing did (branches to labels
that are not declared, `goto` and `fallthrough`, a `continue` to a
labelled switch, writes through parentheses, a format for a function
that is not variadic, `%[1][2]d`, an index too large for 32 bits, a
raw string with a backslash). Four showed code that did nothing and
is gone. The 16 others change no answer: a part past the end of the
file, which `of` never asks for; nodes skipped earlier or later where
none below can hold the part; the order of a width and a precision,
of nested calls and of sibling nodes, where no two parts are the
same; checks of gopls that follow from others or guard what does
not happen (a format without `%`, a literal that is no string, a
place past the end of a literal, the early returns, the argument 0
that no directive has, a node that starts where `func` or a result
list ends); and in the server the choice among packages with as many
files, the packages made for the test of another, which never have
fewer, and the diagnosis steps due before a request, which show only
by time.
