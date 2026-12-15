# crates/rgopls/src/golang/implementation

The implementations of what a selection names: gopls's
`golang.Implementation` (`internal/golang/implementation.go`) and
its index of method sets (`internal/cache/methodsets`), as far as one
file, its types and the store of a view say. `../../serve` holds the
request and walks the packages.

- `mod.rs` is `asked`, what a selection asks about: the functions of
  a `func` or `(` (`funcs`), or a type or method (gopls's
  `implementsObj`, with its errors for every other kind of name), and
  `Relation`, whether the answers are subtypes or supertypes.
- `funcs.rs` is gopls's `implFuncs`, `funcUses` and `funcDefs`: at
  the `func` of a function declaration or literal the dynamic calls
  and function types of its type, at the `func` of a function type
  the functions of that type, at the `(` of a dynamic call the
  functions of the callee's type.
- `local.rs` is gopls's `localImplementations`: the query at the
  declaration of a type or method, and the type names and methods
  of one file of a package that declares it that relate, by
  `implements` with `unify` over the types themselves.
- `msets.rs` is gopls's `methodsets` index, made on demand: the
  method set of a type (of its pointer for a concrete one, without
  generic methods), the key of the query and `search` over the types
  of a package in the store.
- `fingerprint.rs` is gopls's fingerprint of a type, an S-expression
  that leaves type parameters open, and `matches`, its unification
  of two fingerprints.
- `unify.rs` is gopls's `unify` of two types in the store, binding
  type parameters, for the local search and the functions.

## What gopls does, and this copies

- An interface's implementations are concrete types and interfaces
  that have its methods; a concrete type's are the interfaces it
  has. A type without methods has none, `null`.
- The local search walks the files of every package of the
  declaring file, the test variants too; the global search walks every
  other package of the view but those between a test and its
  package, and those with the path of the object's package.
- A method promoted from another package is placed by its package
  that is not built for a test; without one it has no place.
- `error` among the answers adds the `error` of the file of package
  `builtin`.
- At the `func` of a method whose signature an interface's method
  has, gopls fails: the interface's function type has no position,
  and its error names an offset of its own set of files. rgopls
  refuses by name there.

## Proof

See `../CLAUDE.md`.
