# crates/rgopls/src/golang/completion

What an editor may insert at a place in a Go file: gopls's
`internal/golang/completion` (9,675 lines of Go), as far as it is
built. `complete` takes the checked file and the place and returns
`Completion`: the items in gopls's order, nothing where gopls answers
nothing, `Unbuilt` with the words of what gopls would do that is
not built here, or `Unread` where it offers packages the file does
not import and the server has not read goimports' Go environment yet
(the server reads it and asks again). The server turns items into
JSON.

The order of the work is gopls's `Completion`: the early refusals,
the name around the place (`surround.rs`), what is expected there
(`infer.rs`, `typenames.rs`), the candidates (`collect.rs`,
`lexical.rs`), the deep search below them (`deep.rs`), statements,
then the sort by score and label. An item is made when a candidate is
found, as in gopls, so the index of each candidate, which the server
writes as `sortText`, counts items an editor without snippets never
sees.

- `mod.rs` is `complete`, `Asked`, `Options` with its `Switches`,
  `Item` (with the edits that add its import), `Kind`, the `Completer`
  that one request uses and its run in gopls's order.
- `sources.rs` is `Sources`, what the server tells a completion: the
  file of the built-ins, the import paths of the dependencies,
  `Unimported` (the packages of the view with goimports' relevance)
  and `Members` (the exported members of the packages of one name,
  where gopls looks for them); and `Want`, what an answer asks for.
- `surround.rs` is the name around the place and the matchers.
- `candidate.rs` is `Candidate` and `Obj`, an object of the store or
  one gopls makes up (a variable or type name of its own).
- `place.rs` is the syntax around the place: the function, the
  composite literal, the types recorded, the chain of objects before
  a dot, the other cases of a switch.
- `infer.rs` is `Inference`, what a candidate should be:
  `expectedCandidate`.
- `typenames.rs` is `TypeNames`, what a type name should be:
  `expectTypeName`.
- `typeargs.rs` is what an index of a generic type or function
  expects: the type argument's constraint, and the refusal where
  gopls infers it from the result types (`inferExpectedTypeArg`).
- `types.rs` is the kinds of types and the small predicates.
- `matching.rs` is whether a candidate fits what is expected.
- `printf.rs` is the kinds a printf verb wants.
- `builtin.rs` is what the built-in functions want and their
  signatures as the file of built-ins writes them.
- `collect.rs` is the making of the completer with gopls's early
  answers, the refusals of what is not built, selectors, package
  members, fields and methods, and `pow`, Go's `math.Pow` for a whole
  exponent, which scores must use to round as Go does.
- `lexical.rs` is the names in scope and the type gopls injects where
  no name fits. A name whose type is invalid becomes a made-up
  variable whose type text is the type it was declared with, as
  written (gopls's `resolveInvalid`): `Made::stands_for`.
- `postfix.rs` is where gopls would offer a postfix snippet: a label
  matches and a template may apply (any where the selector is a
  statement, else those of slices, maps, arrays, channels, strings
  and byte slices). The completion is then refused.
- `unimported.rs` is the packages the file does not import offered
  by name (`unimportedPackages`): those of the view first, by
  relevance, then those of the standard library, five at most, and
  the edits that import one (`importEdits`, through `goimports`).
  Where more packages of the standard library match than gopls
  offers, gopls picks in the order of a Go map, so its answer changes
  from run to run; rgopls takes them in the order of their paths.
- `members.rs` is the members of a package the file does not import
  after its name and a dot (gopls's `unimported`): the packages of the
  view the package imports, Go's library (the manifest's signatures),
  the other packages of the view, those a file imports by that name,
  each item straight to the list with its score; and `exported`, the
  members of a file from its workspace symbols.
- `mods.rs` is what the modifiers of a candidate write around it:
  `&`, `*` and `<-` before, a call, a slice, `...` or an index after.
- `deep.rs` is the search below candidates and the scores.
- `format.rs` is the item of a candidate: label, detail, kind.
- `docs.rs` is the object whose documentation an item shows and
  `documentation`, its doc comment read as hover reads it.
- `snippet.rs` is the snippet builder and the snippet of a call.
- `keywords.rs` and `labels.rs` are the keywords and labels that fit.
- `statements.rs` is the statements gopls offers (`append`, `if err`,
  `return`), only where an editor takes snippets.

Not built, refused by name: packages outside the view and the
standard library that goimports' scan of `GOPATH`, the module cache
or a vendor directory would find, members that only the index of the
module cache has, literals (`literal()` when snippets are on), postfix snippets,
field names in struct literals, import paths, comments, package names,
test function names, fuzz targets, calls of generic functions with
inferred results, and `completionItem/resolve`.

Traps:
- gopls's math is float64 with Go's rounding: no `mul_add`, and
  powers through `pow`, never `f64::powi`.
- `resolveInvalid` changes every name whose type is invalid into a
  variable of a named type called by the declared type's text, empty
  where the spec writes none; the detail shows that text. Matching
  treats it as the invalid type, which go/types assigns as it does a
  named type over an invalid one.
- A built-in function that the view's file of built-ins does not
  declare gets no item: gopls fails to make it and drops it. The
  recorder's stand-in `builtin` declares only `len`, `cap` and `make`.
- A `return` keyword is labelled `return ` when the function's results
  have no names but `_`; compare the name's text, not its length.

Packages the file does not import, 2026-12-19: the 30 asks of
`completedu.tsv` get gopls's answers and the same `go` command calls.
In 999 random sessions of `record.sh completed`, now with
`completeUnimported` on in two of thirteen settings, gopls answers
3,066 asks and rgopls gives the same answer for 2,201 (472 of the 552
that list such packages); the rest are refused by name or lose step
after a refusal, but for 6 where gopls picked other packages of Go's
library (its map order), 12 where rgopls lists nothing (three replayed
on the code before this slice: the same, so older) and one call
snippet.

Members of packages the file does not import, 2026-12-19: the 102
asks of `completedm.tsv` (the library, a package the package imports,
one it names, none, a file at Go 1.22) get gopls's answers. Where two
packages of the view have the name before the dot, gopls walks them
in the order of a Go map; rgopls takes the graph's order.
