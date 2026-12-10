# Document symbols

An editor's outline of a Go file comes from `textDocument/documentSymbol`.
rgopls answers it as gopls v0.24.0 does, from the syntax alone, for the
text the editor has or else the file on disk.

## Sub-features

- An editor that announces
  `textDocument.documentSymbol.hierarchicalDocumentSymbolSupport` gets
  a tree of `DocumentSymbol`: functions, methods named `(*T).M`, types
  with their fields or methods as children, constants and variables,
  each with gopls's detail text. Any other editor gets a flat list of
  `SymbolInformation` for the declarations alone.
- A file with a syntax error is answered from the tree that gopls's
  repair makes of it.
- A file that is no Go file answers `null`. A template by the setting
  `templateExtensions` answers `[]` when it has no `{{`, and code 0,
  `rgopls: document symbols of template files are not built yet`,
  when it has one.
- A file that cannot be read answers `null`, and a log message of
  type 1 says `DocumentSymbols failed: getting file for
  DocumentSymbols: <Go's error>`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.

## How to get to it (user POV)

- The outline or "go to symbol in file" of an editor in a Go file.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), as in
  [Folding ranges](./folding-ranges.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build, `go` and
module drives of [Folding ranges](./folding-ranges.md), whose files
these sessions read.

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" document-symbols-tree -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/symbols.jsonl target/release/rgopls"
$C capture "$RUN" document-symbols-flat -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/symbols-flat.jsonl target/release/rgopls"
$C capture "$RUN" document-symbols-same-tree -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/symbols.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" document-symbols-same-flat -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/symbols-flat.jsonl target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `document-symbols-tree`, by the ids of the session:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, the file on disk: one symbol, `F`, detail `func()`, kind 12,
  range `4:0`-`8:1`, selection `4:5`-`4:6`.
- Id 4, the open text, whose last function lacks its `}`: `S` (kind
  23, detail `struct{...}`) with children `Reader` (detail
  `io.Reader`), `x` and `y` (kind 8, detail `int`), then `(*S).Get`
  (kind 6), `A` (kind 14) and `H` (kind 12).
- Id 5, a file that is not there: `"result":null` and a log message
  of type 1 that starts `DocumentSymbols failed: getting file for
  DocumentSymbols: stat /tmp/verify-rgopls/fold/none.go`.
- Id 6, the `go.mod`: `"result":null`.
- Id 8, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

In `document-symbols-flat` ids 3 and 4 are lists of `location`,
`name` and `kind` for the top symbols alone, `S` first and no
`Reader`. The other answers are as above.

Both `same` drives print `same: 19 lines, the last is "exit code 0"`
and exit 0.

## Gotchas

- The sessions set `diagnosticsDelay` to an hour, as the selection
  session does, so that a slow run sees no diagnosis.
- The recorded proof is in `crates/rgopls/src/golang/symbols/CLAUDE.md`
  and `crates/rgopls/src/serve/CLAUDE.md`; these drives show the binary.
