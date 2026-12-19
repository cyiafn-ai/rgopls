# crates/rgopls/src/golang/inlay

Inlay hints of a Go file: gopls's `golang.InlayHint` and its hint
functions (`internal/golang/inlay_hint.go`).
`crates/rgopls/src/serve/inlay.rs` reads the settings and the range,
and writes the answer.

- `mod.rs` is `Which`, the kinds that the setting `hints` turns on (in
  the order of gopls's `allInlayHints`), `Hint`, `Typed` and `hints`:
  one walk of the nodes below the innermost node that holds the range
  (x/tools' `Cursor.FindByPos` and `Preorder`), which keeps the hints
  of each kind apart and joins them kind by kind; `cut` is gopls's
  `labelPart`.
- `calls.rs` is `parameterNames`, `funcTypeParams` and `ignoredError`,
  with x/tools' `typeutil.Callee` and the functions and methods whose
  dropped error gopls lets pass.
- `literals.rs` is `compositeLiteralTypes` and `compositeLiteralFields`,
  with x/tools' `ImplicitFieldSelections` and `Unpointer`.
- `values.rs` is `variableType` for `assignVariableTypes` and
  `rangeVariableTypes`, and `constantValues`.

## What gopls does, and this copies

- The kinds come from a Go map, so gopls joins them in any order. Here
  they come in the order of `Which::ALL`, each in the order of the
  walk, which is one of gopls's orders. The recorder turns one kind on
  per session, so its answers are steady.
- A range is read only when its start line is before its end line or
  its start character before its end character (gopls's own comment
  calls the test wrong); else the whole file.
- A label longer than 31 bytes is cut to 28 bytes and `...`. A
  character the cut splits is written as one replacement character
  per byte, as Go's JSON writes the invalid bytes.
- `x/tools`' `typeparams.CoreType` is the underlying type of a type
  that is no interface, the shared one of a type parameter, and none
  for any other interface.
- A walk that starts at a spec of `var` asks the spec's declaration,
  which it does not walk, whether it declares variables, as gopls asks
  `cur.Parent()`; the walk notes the specs of each `var` it meets.
