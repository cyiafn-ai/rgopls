# crates/rgopls/src/golang/rename

Renaming: gopls's `golang.PrepareRename` and `golang.Rename`
(`internal/golang/rename.go` and `rename_check.go`) as far as one
checked package and the store of a view say. The server's request
finds the package and its files, hands them here as a `Package` of
`Unit`s, and writes the answer; for a name that other packages
name it hands each of them here in turn.

- `mod.rs` holds the shared types (`Package`, `Unit`, `Subject`,
  `Refusal`, `Unbuilt`, `Prepared`, and `Target` and `Global`, what
  other packages name an object by), `shifts`, where each file of a
  package stands in the store's row of positions, `func_keyword`
  (gopls's `funcKeywordDecl`), `subject`, what a selection renames
  (gopls's `objectsAt` or else the name whose doc comment holds the
  selection), `renamable` (gopls's `checkRenamable`), `prepare`, the
  answer of `prepareRename` after the package clause, and
  `is_valid_identifier`.
- `kinds.rs` is what a renaming asks of an object: gopls's
  `objectKind`, whether it is a method or of its package's scope,
  and `global`, what other packages name it by if gopls finds it an
  object path, and whether those that import its package through
  others can: those that import it through others name a field, a
  method and a type of the package scope.
- `ordinary.rs` is `ordinary`, gopls's `renameOrdinary`: for an
  object that only its own package names the edits or the
  conflicts, the type an embedded field at its declaration renames
  instead, or the `Global` to rename in other packages too.
- `global.rs` is `across`, the renaming in one package of the
  objects other packages name, found by their paths (gopls's
  `DependencyTypes` and `objectpath.Object`): the edits and the
  objects it takes along, or the conflicts.
- `check.rs` is `Renamer`, gopls's `renamer` with its checks: the
  file block, the package block, lexical scopes, labels, struct
  fields, selections and names that another package would no longer
  see (`checkExport`), each conflict with gopls's words and place.
- `methods.rs` is gopls's `checkMethod` on `Renamer`: for a method of
  an interface, conflicts in its method set and in interfaces with
  both names, and the concrete methods that its interface
  constraints take along, or an ambiguity or a change of what an
  interface calls; for a concrete method, a conflict with a field or
  method at depth one, and the interface methods it meets through a
  constraint (or the conflict "would make T no longer assignable"
  when no interface method is renamed).
- `satisfy/` is gopls's `refactor/satisfy`: the interface
  constraints of a package without errors.
- `edits.rs` is `Renamer::edits`, gopls's `update`: every
  identifier that names a renamed object, the name an import without
  one gets, the words of doc comments and the doc links to a renamed
  import, exported name of a package scope or method of an exported
  defined type that is no interface (`[T.M]`), qualified in another
  package by the name its first named import gives the package.
- `doc.rs` reads doc comments: whole words, the doc links of a
  `Link` as Go's pattern finds them, directives, the doc comment of a declaration and the
  identifier whose comment holds a selection
  (`docCommentPosToIdent`).
- `uses.rs` is where a `Renamer` finds the uses of an object, those
  that are no selection (gopls's `forEachLexicalRef`), the place of
  an identifier in the store and the scope around it (x/tools'
  `EnclosingScope`).
- `receivers.rs` is `receivers`, gopls's `renameReceivers`: at the
  declaration of a receiver, the receivers of the type's other
  methods too.
- `imports.rs` is `imported`, the renaming of the name an import
  without one gives a package that is renamed (gopls's
  `renameImports`): the first free name of the new name, `new1`,
  `new2` and on, in the file and package scopes, and its edits or
  conflicts. Where the name stays the new name, the first edit, the
  import itself, is left out.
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

- A signature at `func` is refused by name (`Unbuilt`); gopls's
  answer there is the next slice.
- gopls's satisfy constraints are a Go map, so when several
  constraints conflict, the one gopls reports changes run to run.
  Here they are in the order of the source, and the first conflict is
  reported.
- gopls's conflict "would make it unexported" names a use that it
  takes from a Go map; the recorder writes `$USE` there. Here it is
  the first use.
- gopls's `forEachLexicalRef` also leaves out the keys of struct
  literals and what is inside a literal without a type; here only
  selections are left out. A key of a struct literal is a field,
  which no lexical check asks about, so only a broken literal can
  tell.
- gopls lists the changed files in the order of a Go map; rgopls
  sorts them by URI, and so does the recorder.

## Proof

See `../CLAUDE.md`.
