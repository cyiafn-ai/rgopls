# Workspace symbols

An editor searches the symbols of the whole workspace with
`workspace/symbol`. rgopls answers as gopls v0.24.0 does: up to 100
`SymbolInformation`, best first, from the files of the packages of
every view, matched by the settings `symbolMatcher`, `symbolStyle` and
`symbolScope`.

## Sub-features

- Each function, method (as `Recv.Name`), type, variable and constant
  declared at the top of a file, and the fields, methods and embedded
  types of struct and interface types, by the path of names they are
  declared in (`T.Field.Inner`).
- A query of fields: `^prefix`, `'exact`, `suffix$` (matched without
  regard to case when the field has no capital) or a fuzzy field;
  several fields must all match.
- `symbolMatcher`: `FastFuzzy` (the default), `Fuzzy`,
  `CaseSensitive`, `CaseInsensitive`. `symbolStyle`: `Dynamic` (the
  default) names a symbol with as much of its package as the match
  needs, `Full` by the package path, `Package` by the package name.
  `symbolScope`: `all` (the default) searches every package of the
  view, `workspace` only the user's own. `directoryFilters` leave
  files out.
- Each answer has `containerName`, the package path.
- An empty query, and a query that matches nothing, answer `null`.

## How to get to it (user POV)

- "Go to symbol in workspace" in an editor.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), the build and `go` drives of
[Folding ranges](./folding-ranges.md), and the `references-module`
and `references-listing` drives of [References](./references.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" workspace-symbols-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/workspace-symbols.jsonl target/release/rgopls"
$C capture "$RUN" workspace-symbols-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/workspace-symbols.jsonl target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `workspace-symbols-session`, over the folder `refs` of
[References](./references.md) with no file open:

- Id 2, `Step`: one symbol, `Step`, kind 14 (constant), in
  `lib/l.go` at line 4, characters 6 to 10, with `containerName`
  `example.com/refs/lib`.
- Id 3, `lib.name`: `lib.Name`, kind 13 (variable): the match starts
  in the package name, so the name keeps it.
- Id 4, `grow$`: `T.Grow`, kind 6 (method), in `r.go` at line 8.
- Ids 5 and 6, an empty query and `zzzz`: `null`.
- Exit code 0.

`workspace-symbols-same` prints `same: 13 lines, the last is "exit
code 0"`.

## Gotchas

- gopls ranks on several goroutines, so symbols of one name and score
  come in either order there. rgopls sorts each run of one name by
  URI and place, and the recorder sorts gopls's answers the same way.
- A `^prefix` field is matched against the qualified name in the
  `Dynamic` style (`example.com/refs.T`), so `^T` finds nothing.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/sought*.tsv` and the random ones of
  `record.sh sought`. This drive shows the binary.
