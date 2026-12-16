# crates/rgopls/src/golang/rename/satisfy

x/tools' `refactor/satisfy` (`find.go`): the pairs (interface, type)
that a package needs assignable, which a renaming of a method keeps
true. gopls asks only for a package free of parse and type errors.

- `mod.rs` holds `Constraint`, `constraints` and `Finder`, the walk
  over expressions: assignments, calls (with the special built-ins
  `append`, `delete`, `make`, `new` and the `unsafe` ones),
  conversions, comparisons, type assertions and selections.
- `literals.rs` assigns each element of a composite literal to its
  field, key or element type.
- `stmts.rs` walks declarations and statements: value specs,
  assignments, returns, sends, switches, type switches and ranges.
- `types.rs` holds the predicates that the walk needs and gotypes
  does not have: Go's `AssignableTo` for typed values, the normal
  terms of a type parameter or interface, tuple types and `deref`.

## What Go does, and this copies

- `CallExpr` with `...` keeps the ellipsis, so the finder's check for
  a spread argument never fires; constants stop the descent; an
  instance in an index expression is no index; a conversion is an
  assignment of the argument to the type.
- The pairs are a set, here in the order found with duplicates left
  out.
