# crates/gocheck/examples/bench

- `funcs.rs` makes the files of the cases of functions: functions
  and methods, calls, bodies of statements, function literals,
  local types, control flow, labels, type switches with
  `select`, and range statements.
- `generics.rs` makes the file of the case of generic types: 1,000
  declarations of generic struct, map, slice, function and interface
  types and aliases with their constraints, none of which is given
  type arguments, and the file of the case of instances: 1,000
  declarations of generic struct, map and slice types, variables and
  literals of their instances, struct types that embed and hold
  instances, and values that select through them. The file of the case
  of aliases is the same with generic aliases of struct, map and
  slice types. The file of the case of generic functions is
  1,000 functions with type parameters of eight kinds, none of them
  called, whose bodies add, compare, index, slice, range, convert
  and call built-in functions on values of type-parameter type.
- `imports.rs` makes the two files of the case of imports, a package
  of 125 groups of declarations and one of 1,000 declarations that
  use them, and the file of the case of package `unsafe`, 1,000
  declarations of sizes, offsets, pointers and slices made of them,
  and is the importer of that one package and of `unsafe`.
- `main.rs` times the check of packages of constant, variable and
  type declarations after the parser: a block of ten constants, a table of
  1,000 constants of eight kinds that refer to earlier ones, 1,000
  constants with an error each, one constant that joins 10,000
  strings, 2,000 constants that each refer to the next, 20 files of
  200, 1,000 variables of eight kinds that refer to earlier and
  later ones, 1,000 lines of types made of names, pointers, arrays,
  maps and channels, 1,000 lines of struct and function types
  with variables of them, 1,000 lines of interface types that
  embed each other with variables of them, 1,000 lines of struct
  and interface types with variables whose values select their
  fields and methods, and 1,000 lines of struct types with
  variables whose values are struct, slice, map and array literals
  inside each other, 1,000 lines of index and slice expressions,
  1,000 lines of type assertions, and 1,000 lines of calls of
  built-in functions (`make`, `len`, `cap`, `min`, `complex`, `new`,
  `copy`, `real`, `imag`). The cases of functions are in `funcs.rs`.
  The case of imports checks two packages into one store, the second
  importing the first, and its work is that of both. The first line
  of the output is the memory that the answer for 100,000 constants
  holds. `../../tools/gobench/main.go` is the same program for Go's
  `go/types`.

The work of a case is the errors plus the names of the package, and
both programs must print the same. A case added here is added to the
Go program too, with the same name, so that the two outputs join line
by line.
