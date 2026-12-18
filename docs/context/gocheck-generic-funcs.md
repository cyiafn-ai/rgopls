---
name: gocheck slice 14b, generic functions
description: Read before slice 14c (generic calls) or 14d (generic receivers); Go facts, design, traps
---

Thread "Build the Go type checker", 2026-12-13. PR 149 (`feat(gocheck): check generic functions as go/types does`). One PR, not the two-PR split planned before.

Scope that landed: generic function declarations and their bodies with every operand rule for type parameters. Still declined: any name that stands for a generic function outside its declaration (`generic_function`, `generic_function_named` in `src/instances.rs`; recorder `usesGeneric` in `built.go`), receivers with type arguments, methods with own type parameters (by syntax). The old decline "array length naming a type parameter" is gone on both sides. `mayDecline` again allows `unbuilt` for a package with a FuncDecl with type parameters. Design: `crates/gocheck/src/CLAUDE.md` "Generic functions"; proof and breaks: `crates/gocheck/CLAUDE.md` "### Generic functions".

Go facts:
- `typeset`/`underIs`/`TypeParam.is` call their function once with nil for a set without specific types.
- `assignableTo`/`convertibleTo` share one `cause` pointer down their term loops: an older cause can be what shows.
- A constant converted to a type parameter is a value, not a constant; untyped constant assigned to P stays a constant of type P in `Info.Types`.
- `sliceExpr` over a type set goes on with `string` after "different underlying types" if a string term was seen.
- `indexExpr` length = shortest array unless the first term has none.
- real/imag/complex of P make a new type parameter of the same name (applyTypeFunc) after a soft go1.18 error.
- Comparison without cause blames the second operand when it alone is a type parameter (place too).
- `new_target` of a type parameter computes the constraint's type set: in an old file `embedding interface element` comes before what a conversion's argument names (only in a signature, array length).
- A generic function named where a type is wanted: Go never reads its declaration; count the names in the written list (`func T [...]T` has a list with none).

Traps: `cmp.sh` said "all agree" when the checker did not compile; fixed to look for the test result. Server tests in `crates/rgopls` used `func F[T any]` as an unchecked seed: use a receiver with type arguments.

Numbers: 1,315,455 records agree; ~247,000 Go-answered records declare a generic function; unbuilt 99,637. Breaks 383: 233 fail, 140 no compile, 10 harmless. `check/tparams` 4.85 ms vs 26.6 ms. Old cases -5.7% to +2.1% instructions.

Next: 14c generic calls with inference and explicit instances (also mono `localNamedVertex`), 14d generic receivers (Go 1.27 also has generic methods), then `IgnoreFuncBodies` for the server.
