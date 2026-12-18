---
name: rgopls completion engine
description: Read before changing golang/completion or serve/completion.rs, or recording completion seeds
---

Slice 2 of "Build code completion" (2026-12-18): `golang/completion`
(gopls `internal/golang/completion` minus what is refused),
`serve/completion.rs` (gopls `server/completion.go`), seeds
`serve/tests/completed{,s,r,l,p}.tsv`, test `serve/tests/completions.rs`.

Design:
- `Completer` holds one request; its steps are free functions taking
  `c: &Completer` or `&mut Completer` (clippy `multiple_inherent_impl`
  forbids impl blocks per file). Objects gopls makes up are
  `candidate::Made` in `c.made`, named by `Obj::Made(index)`.
- Refusals are `c.refuse(&'static str)`: the whole answer becomes the
  error `rgopls: ... is not built yet`. Refuse only where gopls would
  offer the unbuilt thing (labels match, template may apply), so lists
  without it are still answered.
- `Completion::Failed(MapError)` and a file that cannot be read give
  no items after gopls's log `no completions found: <err>\n\tposition=L:C`.

gopls facts:
- `resolveInvalid` replaces every name of an invalid type (path-local
  scopes, the file for the package scope) with a Var of a Named type
  whose name is the printed declared type, empty without one; last
  matching spec wins.
- `formatBuiltin` fails, and the item is dropped, for a built-in the
  builtin file does not declare.
- protocol `TextEdit` writes `range` before `newText`;
  `InsertReplaceEdit` writes `newText`, `insert`, `replace`.
- Import path completion runs `go env` for goimports: seeds must not
  ask there (the recorder skips import lines).
- Postfix templates without a statement: last, append, split, join,
  len, tostring, tobytes.

Proof: 208 recorded requests, 172 equal, 36 refused by name (literals,
struct field names); a lsp-same session equal; 15 more marker
tests pass (13 completion/, fixedbugs/issue71044, rename/prepare).
Seeds: `$W/dump -gopls $W/gopls -sessions=0 -about=completed` (and
completeds, completedr, completedl, completedp); one d.go session per
editor is up to 700 kB.

Traps: wildcard match arms fire `wildcard_enum_match_arm`, and long
variant lists trip the duplicate-token check: use if-let chains.
Files over 500 lines, functions over 60: split. `float_cmp`: compare
with `partial_cmp`.
