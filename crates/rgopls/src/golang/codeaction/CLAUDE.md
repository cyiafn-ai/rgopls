# crates/rgopls/src/golang/codeaction

The code actions of a part of a Go file: gopls's `golang.CodeActions`
and its producers, as far as they are built. A producer here decides
only whether it applies and what it offers: a title and the command
or fix that makes the edits. `fixes.rs` makes the edits of the fixes
that are built, which gopls makes in `codeAction/resolve` or
`workspace/executeCommand`.

Invariant: a producer that cannot tell for certain whether it applies
returns an `Unbuilt` that names what is missing, and the server then
refuses the whole request. The marker tests ask for every kind at
once, so one unbuilt producer refuses every answer there.

- `mod.rs` is the order of the producers (`KINDS`, gopls's
  `codeActionProducers`), `Ask`, what one request says of the file,
  its range and the editor, `Typed`, the checked package when a
  producer needs types, and `produce`, which asks one producer.
- `rewrite.rs` is the rewrites that read the syntax alone: change
  quote, eliminate a dot import, add and remove struct tags.
- `invert.rs` is invert if: when it applies and its fix.
- `fixes.rs` is gopls's `ApplyFix`: which fixes are built, and the
  edits of one, as `Edit`s in the checked text and in gopls's order.
- `source.rs` is the source actions that only read: add test,
  assembly, doc, free symbols, split package, test, compiler
  details and gopls's doc features.
- `imports.rs` is organize imports where goimports would change
  nothing.
- `extract.rs` is extract function, method, variable, constant,
  every occurrence of them, and to a new file.
- `same.rs` is `astutil.Equal` with the test of names that extract
  of every occurrence uses, and `occurrences`.
- `inline.rs` is inline a call and inline a variable.
- `assigned.rs` is x/tools' `IsAssignedOrAddressTaken`, which inline
  a variable asks of each use.
- `lines.rs` is split and join lines, and their fixes.
- `params.rs` is remove an unused parameter and move a parameter
  left or right, with the `gopls.change_signature` arguments.
- `fill.rs` is where fill struct and fill switch do not apply; where
  they do, it refuses, since their titles and edits are not built.

gopls facts:
- A producer with `allowResolve` puts its command in `data` when the
  editor resolves edits (`resolveSupport` lists `edit`); otherwise
  in `command`.
- Inline a call is skipped for an automatic request with an empty
  range, and needs the call's `(` on the line where the range starts.
- Remove a parameter needs a package without parse or type errors in
  any compiled file.
