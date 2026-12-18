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
- `variable.rs` is the fix of extract variable and constant, of one
  expression or every occurrence: where the declaration goes, its
  names and its text.
- `insert.rs` is where the declaration of an extracted variable goes
  in a function body: gopls's `stmtToInsertVarBefore`.
- `same.rs` is `astutil.Equal` with the test of names that extract
  of every occurrence uses, and `occurrences`.
- `inline.rs` is inline a call and inline a variable.
- `assigned.rs` is x/tools' `IsAssignedOrAddressTaken`, which inline
  a variable asks of each use.
- `lines.rs` is split and join lines, and their fixes.
- `params.rs` is remove an unused parameter and move a parameter
  left or right, with the `gopls.change_signature` arguments.
- `fill.rs` is fill struct: x/tools' `fillstruct.Diagnose`, "Fill T"
  for each struct literal at the selection that lacks fields, with
  the helpers its fix shares (promoted fields from Go 1.27, implicit
  field selections, fillable fields). Literals of a type parameter are
  refused by name.
- `filled.rs` is the fix of fill struct: `fillstruct.SuggestedFix`
  and `populateMissingFields`, the literal with a value for each
  missing field and its comments, formatted by `gofmt::source`.
- `matching.rs` is gopls's `fillreturns.MatchingIdents`: the names
  declared before a place whose types fit, which fill struct fills
  fields with by `gofuzzy::best_match`.
- `zero.rs` is `Speller`: gopls's `populateValue` and x/tools'
  `ZeroExpr` and `TypeExpr`, written as Go's printer writes the trees
  they make.
- `cases.rs` is fill switch: x/tools' `fillswitch.Diagnose`, the
  missing cases of a switch over an enum or an interface with a
  default case that panics, as edits gopls puts in the code action
  itself. It refuses switches over generic types.
- `addimport.rs` is x/tools' `refactor.AddImport`: the name a file
  reaches a member of a package by at a place, and the edits that
  import it where no import reaches the place.

gopls facts:
- A producer with `allowResolve` puts its command in `data` when the
  editor resolves edits (`resolveSupport` lists `edit`); otherwise
  in `command`.
- Inline a call is skipped for an automatic request with an empty
  range, and needs the call's `(` on the line where the range starts.
- Remove a parameter needs a package without parse or type errors in
  any compiled file.
- Extract variable prints its declaration with `format.Node`, whose
  output depends on the lines of the expression and not on its
  columns. `variable.rs` writes the declaration with the text of the
  expression, parses it and prints the new tree, so the lines stay.
- The positions of scopes and objects in the store are those of the
  package's row: the file's own positions plus the start of its file
  scope. `variable.rs` lifts and lowers between the two.
- `extract::extractable`, `on_left` and `occurrences` give gopls's
  words for an expression it does not extract, which a command shows
  as `cannot extract: <words>`.
- Fill switch edits are mapped with the text as given (gopls's
  `suggestedFixToDocumentChange` reads the file's content), while
  their offsets count in the repaired text (`File::given_range`).
- A type of the universe gets no cases: its scope has no exported name
  and none of the package. An alias is not a defined type for fill
  switch: neither as the type of the value nor as a case.
- Fill struct's action is a `gopls.apply_fix` at the literal's own
  range (`Argument::Fix` with a range), not the request's. Its fix
  reads only the start, takes the innermost literal there and maps
  its edit with the text as given. The edit ends after the `}`.
- Go's comment map ties a comment on the last line of a statement,
  declaration, spec or field to that node, not to a literal inside, so
  `//@` markers after a literal stay out of the fill. Comments in the
  literal are printed before or after their element, and those after
  the last element are dropped, as gopls does.
- `MatchingIdents` puts a name under the one wanted type that is its
  own (the same `TypeId`, as Go's pointer equality), and only failing
  that under every equivalent type. Go gives package names and labels
  the invalid type, which an interface field takes.
- gopls panics (index out of range) when it extracts every occurrence
  of an expression in the signature of a function declaration, and
  in a function declaration without a body; rgopls refuses both by
  name.
