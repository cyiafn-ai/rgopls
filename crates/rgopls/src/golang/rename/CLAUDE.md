# crates/rgopls/src/golang/rename

Renaming: gopls's `golang.PrepareRename` and `golang.Rename`
(`internal/golang/rename.go` and `rename_check.go`) as far as one
checked package and the store of a view say. The server's request
finds the package and its files, hands them here as a `Package` of
`Unit`s, and writes the answer.

- `mod.rs` holds the shared types (`Package`, `Unit`, `Subject`,
  `Refusal`, `Unbuilt`, `Prepared`), `shifts`, where each file of a
  package stands in the store's row of positions, `func_keyword`
  (gopls's `funcKeywordDecl`), `subject`, what a selection renames
  (gopls's `objectsAt` or else the name whose doc comment holds the
  selection), `renamable` (gopls's `checkRenamable`), `prepare`, the
  answer of `prepareRename` after the package clause, and
  `is_valid_identifier`.
- `kinds.rs` is what a renaming asks of an object: gopls's
  `objectKind`, whether it is a method or of its package's scope,
  and `named_outside`, whether gopls finds it an object path.
- `ordinary.rs` is `ordinary`, gopls's `renameOrdinary` for an object
  that only its own package names: the edits, the conflicts, or the
  type an embedded field at its declaration renames instead.
- `check.rs` is `Renamer`, gopls's `renamer` with its checks: the
  file block, the package block, lexical scopes, labels, struct
  fields and selections, each conflict with gopls's words and place.
- `edits.rs` is `Renamer::edits`, gopls's `update`: every
  identifier that names a renamed object, the name an import without
  one gets, the words of doc comments and the doc links to a renamed
  import (exported objects, whose links gopls edits too, are refused
  before).
- `doc.rs` reads doc comments: whole words, the doc links to an
  import as Go's pattern finds them, directives, the doc comment of a declaration and the
  identifier whose comment holds a selection
  (`docCommentPosToIdent`).
- `uses.rs` is where a `Renamer` finds the uses of an object, the
  place of an identifier in the store and the scope around it
  (x/tools' `EnclosingScope`).
- `receivers.rs` is `receivers`, gopls's `renameReceivers`: at the
  declaration of a receiver, the receivers of the type's other
  methods too.
- `signature.rs` is `placeholder`, the signature gopls offers at the
  `func` of a declaration, printed on one line with names for blank
  and unnamed parameters (`nameBlankParams`).

## What gopls does, and this copies

- `prepareRename` at the `func` of a function declaration offers its
  type without the name, `func(a int) (r int)` or `func[T any](x T)`,
  with `_0`, `_1` and so on for parameters that have no name or are
  blank. At an import without a name the range is empty at the
  import's start, and with a name it is the name.
- A selection in the doc comment of a declaration renames the
  declared name where the comment holds it as a word.
- Go's `\b` and `\w` are ASCII only, so a word next to a letter
  that is not ASCII is still a word; the doc-link pattern takes one
  character after `]`, so two links side by side match once.
- `isDirective` of gopls does not know `extern` and `export`.
- Conflicts stop at the first object that has one and are joined
  with line feeds, each after `dir/file.go:line:column:` and a space
  unless it starts with a tab.

## Differences from gopls

- Renaming an object that other packages can name, a method, a
  package, and a signature at `func` are refused by name
  (`Unbuilt`); gopls's answers there are the next slices.
- gopls's conflict "would make it unexported" names a use that it
  takes from a Go map; the recorder writes `$USE` there.
- gopls lists the changed files in the order of a Go map; rgopls
  sorts them by URI, and so does the recorder.

## Proof

See `../CLAUDE.md`.
