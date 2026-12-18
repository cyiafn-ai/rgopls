# crates/gocheck/src

The files follow Go's `go/types` at Go 1.27, and each names the Go
functions it is. Everything outside `checker.rs` is a function that
takes the `Checker`, because a type has one `impl` block here.

- `lib.rs` declares the modules and names what the crate offers.
- `checker.rs` is `check`, `Config`, `Checked` and the `Checker` with
  its `Env`: Go's `Checker`, `checkFiles` and `initFiles`. What a
  slice adds goes elsewhere where it can.
- `declinfo.rs` is `Decl`, `Declares` and `Group`, what a declaration
  of the package declares: Go's `declInfo`.
- `built.rs` is `Unchecked`, why a package gets no answer, `built`,
  the rule on the syntax that decides it, and `Built`, an expression
  by its kind as far as the kind is checked.
- `source.rs` is `Source`, a file as the checker takes it, and
  `Files`, the positions of all files in one range and their text
  with `//line` comments applied, and the directory of a file as Go's
  `dir` gives it.
- `imports.rs` is `Importer`, where the packages of imports come
  from, and the imports of a file: Go's `importPackage`,
  `validatedImportPath`, the import case and the end of the file loop
  of `collectObjects`, and `unusedImports`.
- `version.rs` is `Lang` and `Since`, what a Go version allows, the
  version a `//go:build` line asks for and the version a file gets,
  and Go's `verifyVersionf` and `versionErrorf` as methods of the
  checker.
- `resolve.rs` declares the constants, the variables and the types
  of the package scope: Go's `collectObjects`, `arityMatch` and
  `declarePkgObj`.
- `funcs.rs` is the functions and methods of the package: their part
  of `collectObjects`, `resolveBaseTypeName`, `funcDecl`,
  `collectMethods` and `checkFieldUniqueness`.
- `stmt.rs` is a body and its statements: Go's `funcBody`, `usage`,
  `stmtContext` (`Ctxt`), `stmtList`, `openScope`, `simpleStmt`,
  `stmt` for the statements that are built and `suspendedCall`.
- `flow.rs` is control flow without labels: Go's `if`, `for` without
  `range`, expression `switch` with `caseValues` and
  `multipleDefaults`, `select`, and `break`, `continue` and
  `fallthrough` against the context.
- `typeswitch.rs` is a type switch: its case of Go's `stmt`,
  `caseTypes` and `isNil`.
- `range.rs` is a `for` statement with a `range` clause: Go's
  `rangeStmt` and `rangeKeyVal`.
- `terminating.rs` is Go's `isTerminating`, `isTerminatingSwitch`
  and `hasBreak`.
- `labels.rs` is the labels of a body and the branches to them: Go's
  `labels`, `blockBranches` and its `block`.
- `assignments.rs` is assignments of several values and assignments
  as statements: Go's `initVars`, `lhsVar`, `assignVar`,
  `assignVars`, `shortVarDecl`, `assignError` and `returnError`.
- `local.rs` is a declaration in a body: Go's `declStmt`, constants,
  variables and types.
- `scope.rs` declares an object in a scope and reports a name that
  is declared twice: Go's `declare`.
- `decl.rs` checks a declaration, also from the middle of another:
  Go's `packageObjects`, `objDecl`, `constDecl`, `varDecl`,
  `typeDecl` and `isImportedConstraint`.
- `cleanup.rs` is what the checker does with the types it made once
  every declaration is checked: Go's `cleanup` and the `cleanup` of
  each kind of type.
- `tparams.rs` is a type parameter list: Go's `collectTypeParams`,
  `bound` and `declareTypeParam`, the scope of the list, and what
  `collectObjects` asks of the list of a function.
- `delayed.rs` is `Delayed`, a check that waits until every
  declaration is checked, Go's `later` and `processDelayed`, and
  `validVarType`.
- `cycles.rs` is the declarations that lead back to themselves: Go's
  `directCycles`, `validCycle`, `cycleError` and `isComplete`,
  `Member`, a declaration or an instance on the way of a cycle, and
  `on_the_path`, the cycle that a size asks for.
- `validtype.rs` is the types that would hold a value of themselves:
  Go's `validtype.go`, with the instances on the way.
- `mono.rs` is `Mono` and the instances that would need instances of
  themselves without end: Go's `mono.go`.
- `initorder.rs` is `InitOrder`, the order in which the variables get
  their values, and reports values that refer to themselves: Go's
  `initOrder`, `findPath` and `reportCycle`.
- `expr.rs` is `raw_expr`, `expr`, `expr_or_type`, `generic_expr`,
  `non_generic` (Go's `nonGeneric`), literals and `*x`.
- `ident.rs` is a name as an operand or as a type: Go's `ident`, and
  `use` and `use1`, which mark a local variable used.
- `selector.rs` is a selector expression `x.f`: Go's `selector` with
  its branch for a name of an imported package, `lookupError`
  (`alternative` and `why_missing`) and `recordSelection`.
- `literals.rs` is a composite literal: Go's `compositeLit` with the
  type of the literal, the elements of an array or slice literal
  (`indexedElts`) and `element`, an element that may be a literal
  without a type of its own; and a function literal, Go's `funcLit`.
- `structlit.rs` is the elements of a struct literal, by position or
  by the names of fields: the struct case of `compositeLit`, Go's
  `fieldPath` and its `trie` (`Visited`).
- `maplit.rs` is the elements of a map literal and the constant keys
  that it has twice: the map case of `compositeLit` and Go's `keyVal`.
- `assert.rs` is a type assertion `x.(T)`: the case of Go's
  `exprInternal` for it, and `typeAssertion`, also for a case of a
  type switch.
- `index.rs` is an index or slice expression and the indices in it:
  Go's `indexExpr`, `sliceExpr`, `singleIndex`, `index` and
  `isValidIndex`. The keys of an array or slice literal are indices
  too.
- `indexset.rs` is what the types of a type set have in common for
  an index or a slice expression: the type-parameter cases of Go's
  `indexExpr` and `sliceExpr`.
- `typexpr.rs` is a type as written: Go's `typ`, `declaredType`
  (`defined_type`, for the right-hand side of a type declaration),
  `varType`, `typInternal`, `arrayLength`, and `instantiatedType` and
  `genericType` for a type with type arguments.
- `structs.rs` is a struct type as written: Go's `structType`,
  `embeddedFieldIdent`, `declareInSet` and `tag`.
- `signature.rs` is a function type as written: Go's `funcType`,
  `collectParams` and `declareParams`.
- `recv.rs` is the receiver of a method: Go's `collectRecv`, with the
  type parameters that type arguments of the receiver declare,
  `unpackRecv` (`Unpacked`, which the resolver uses too),
  `recordParenthesizedRecvTypes` and `validRecv`.
- `instances.rs` is an instance of a generic type that the source
  writes: what Go's `instantiatedType` does once the type arguments
  are read (`instantiated`) and what it puts off (`check_instance`:
  `recordInstance`, `validateTArgLen`, `verify`,
  `mono.recordInstance`), the same check for an instance of a
  generic function (`check_sig_instance`), and `make_instance`,
  which both kinds are made by.
- `funcinst.rs` is an instance of a generic function: Go's
  `funcInst` with the inference from the function type a value is
  assigned to (`Target`), `instantiateSignature`, and the renaming
  and inference that a call shares with it (`inferred`).
- `funcargs.rs` is the middle of Go's `arguments` for a call of a
  generic function or with generic functions among its arguments:
  the versions, the renamed type parameters of the arguments, the
  inference and its error `in call to f, ...`, and the instances.
- `ask.rs` is the questions about types that can meet an instance
  that is not expanded yet (`under`, `identical`, `is_basic`, the
  lookups and more), each asked through `gotypes::settled`. The
  lookups take the checker: they read the declaration of a method
  that an instance waits for and ask again (`with_methods`).
  A question about a basic type meets no instance and is answered
  before `settled` (`basic`, `gotypes::identical_at_once`).
- `interfaces.rs` is an interface type as written: Go's
  `interfaceType`, and the interface with one element that a
  constraint such as `~int` stands for.
- `union.rs` is an element of an interface that is a type or a union
  of terms: Go's `parseUnion`, `parseTilde` and `flattenUnion`, and
  the check of the terms that waits.
- `typesets.rs` reports what the computation of a type set found:
  the errors of Go's `computeInterfaceTypeSet` (`settle`), and
  `Written`, where an interface type stands.
- `unary.rs` and `binary.rs` are the operators, `comparison.rs` the
  comparisons, also of a case value with the switch's, and `shift.rs` the shifts.
- `call.rs` is a call: a conversion, a call of a built-in function,
  of a function, or the error for what is no function: Go's
  `callExpr`. `conversion.rs` is Go's `conversion` and
  `convertibleTo`; `converts` answers `types.ConvertibleTo` for two
  types alone, as completion asks it.
- `arguments.rs` is a list of values and the arguments of a call:
  Go's `multiExpr`, `exprList`, `genericExprList`, `arguments` and
  `typesSummary`.
- `builtins.rs` is a call of a built-in function: Go's `builtin` with
  the arguments and their count, `len`, `cap`, `clear`, `close`,
  `delete`, `panic`, `print`, `println` and `recover`, and
  `recordBuiltinType`. `makes.rs` is `make`, `new` and `copy`,
  `appends.rs` is `append` with Go's `sliceElem`, and `numbers.rs`
  `complex`, `real`, `imag`, `min` and `max`.
- `unsafes.rs` is the functions of package `unsafe`: their cases of
  Go's `builtin`, `derefStructPtr`, `offsetof` and `hasVarSize`.
- `constant.rs` is whether a constant fits a type, its rounded value
  and the overflow of an operation: Go's `const.go`.
- `untyped.rs` gives untyped operands their types: Go's
  `updateExprType`, `implicitTypeAndValue` and `convertUntyped`.
- `assign.rs` is Go's `assignableTo`, `assignment`, `initConst` and
  `initVar`, and Go's `newTarget`: `ask_target` asks its question,
  `aim_at` keeps what a value goes to, and `new_target` finds the
  function type there.
- `operand.rs` is `Operand`, `Mode` and the text of an operand in a
  message: Go's `operandString`. `expr_text` and `source_text` are
  the text of the source in a message, with `NOT_UTF8` for a byte
  that is no UTF-8.
- `report.rs` is `Error`, `Span` and how an error is reported: Go's
  `error_.report`, `handleError` and `stripAnnotations`.
- `code.rs` is `Code`, Go's error codes with their numbers.
- `info.rs` is `FileInfo`, what is recorded for the nodes of a file:
  Go's `types.Info`.
- `deep.rs` is `nested`, which gives the checker a fresh stack when
  it has gone down far.
- `tests/` compares with Go's recorded answers and tests what no
  recording shows.

## The answer

`check(&mut store, &conf, path, &sources)` answers `Checked`: the
package in the store, the errors in Go's order and a `FileInfo` for
each file, in the order of the files. A `FileInfo` answers `type_of`
(Go's `Info.Types`), `def`, `use_of`, `scope`, `version`, `implicit`
(the variable of a parameter without a name, Go's `Info.Implicits`),
`func_scope` (the scope of a function type, Go's `Info.Scopes`),
`stmt_scope` (the scope of a statement in a body, also `Info.Scopes`),
`spec_scope` (the scope of the type parameters of a type declaration,
`Info.Scopes` again),
`clause_var` (the variable that a clause of a type switch declares,
also `Info.Implicits`), `import` (the package name that an import
spec declares, which for a spec without a name is `Info.Implicits`
too) and
`selection` (what a selector expression selects, Go's
`Info.Selections`).
It reads
the tree of its file, which the caller keeps. A constant has its value
in the store (`Objects::value`). `Checked::init_order` is Go's
`Info.InitOrder`: each step is an `Initializer`, the variables that
get a value, the file of the value and the value as written.
`Checked::stuck` says that Go's checker does not answer this package
(see "Where Go does not come back"). `Checked::base` is where the
first file stands in the store's row of positions ("Imports").
`Config::name` names the package before its files are read, as the
package does that gopls hands to Go's `NewChecker`: a file of another
name is then `package X; expected package Y` and left out, the first
file too. Empty, the first file names the package, as in
`Config.Check`.

## What is checked so far

`built` allows files whose declarations are imports of any package
but `C`, `const`, `var` and `type` declarations, the last also with
type parameters, functions and methods with and without type
parameters, with every statement and every expression,
calls of generic functions and their instances among them. A struct type with a tag that is no
UTF-8 is declined while it is checked. An interface type with more than 12 methods, two of
them of one name, is declined too ("Differences from Go"). Anything
else (an import of `C`) is
`Unchecked`, so no answer is ever half right. The
recorder applies the same rule (`tools/gofixtures/built.go`), and a
record is Go's whole answer or the word `unbuilt`.

`Checker::decline` notes the reason and the check goes on, so that no
function needs a way out. `finish` drops the answer.

## One table for Go's two maps

Go records typed expressions in `Info.Types` and keeps untyped ones in
`check.untyped` until an outer expression settles their type, and
records what is left at the end. Here both are one row per expression
in `FileInfo`: `Slot` has the type, the mode, the place of the value
and `pending`, which says the row is Go's `untyped` entry. `Slots` of
`gosyntax` numbers the expressions of a tree, so a row is found without
hashing.

A group of constants that share one value has the value checked once
for each constant, so one expression is recorded several times. Go's
`Info.Types` then keeps the last typed record while `untyped` has a
newer one, and shows the typed record again when the untyped one is
deleted without a new record (a shifted operand that is no integer, a
constant that does not fit). `remember` puts such a row aside in
`hidden` and `forget` brings it back. `seal` lets `hidden` go when the
package is checked.

## Variables

A variable is declared like a constant, with `Declares::Var` in its
`Decl`. Several names with one value (`var a, b = x`) share one
`declInfo` in Go. Here they are a `Group`: its variables, also those
that the scope refused (`init`), and its owner, the first declaration
of it. `Env::decl` is the owner while the value is checked, so what
the value refers to is kept once, and `init_order` gives every
variable of the group the same references. The one value of a group
is a call with as many results or a value with `, ok`; anything else
is Go's `assignment mismatch` (`init_vars`).

`init_order` is Go's algorithm with another queue. Go changes the
place of a declaration in its heap when one it waits for is taken.
Here a new entry is pushed and the old one is passed over when it
comes up, which gives the same order because Go's order is total:
constants first, then the fewest references still open, then the
place in the source. `InitOrder` keeps the variables of all steps in
one list, so a step costs no allocation.

## Types

A type declaration is a `Decl` with `Declares::Type`, which has the
place of the `=` of an alias. `type_decl` makes the type with
`declare_named` or `declare_alias` of `gotypes` before it reads the
right-hand side, so that the type can be inside itself, and `set_rhs`
gives it the right-hand side afterwards. What the type stands for is
found when it is first asked for and kept (`gotypes`, "Types that are
declared late"). `cleanup` settles every type of `Checker::declared`
at the end.

Four checks find a type that is inside itself in a way Go refuses:

- `direct_cycles` runs before any declaration is checked and reports
  names that name each other with nothing between (`type A B; type B
  A`). It reads the syntax alone.
- `valid_cycle` judges the cycle that `obj_decl` closes when it
  reaches a declaration on `Checker::path` again: constants and
  variables alone are left to the order of the values, types need a
  definition among them.
- `is_complete` is asked before the type under an operand is read
  (`*x`, `<-x`, a conversion to it), and reports the cycle when the
  type is still being declared. Names that a broken file leaves
  holding each other, none on the path, Go walks until its stack
  overflows: the walk stops after more steps than there are
  declarations and declines the package as `Deep`.
- `valid_type` runs with the delayed checks and reports a type whose
  value would hold a value of itself (`type T [2]T`, `type T struct {
  a T }`). It looks into arrays, the fields of structs and the types
  that defined types are defined as. Without type parameters Go's
  `nest` and `path` are one list. A defined type whose right-hand
  side holds no values of another type gets no place in the list,
  which is most of them.

`cycle_error` makes the right-hand side of a type at the start of the
cycle invalid, as Go does.

### Where Go asks

Because a type keeps what it stood for when it was first asked, each
place where Go asks is part of the answer: `type T [2]T` ends as the
invalid type, unless something asked what is under `T` before
`valid_type` came. The places Go asks without using the answer are
written as calls that do nothing else:

- `ask_target` (Go's `newTarget`, which looks for a function type to
  infer from) asks what is under the type a value goes to: in
  `assignment` after the untyped operand has its type, in `var_decl`
  and `init_vars` for a variable with a declared type before the
  value is checked, in `assign_var`, and in a conversion before its
  argument is checked. `new_target` asks again for a generic
  function only, which needs the answer.
- `declared` and `non_generic` (Go's `isGeneric`) ask what an alias
  stands for: for every type as written and for the type of every
  valid operand that may not be generic.
- `named` in `cycles.rs` (the `name` of Go's `cycleError`) asks the
  same of the type of each object it writes, after the type at the
  start is made invalid. So an alias on a reported cycle stays
  invalid though `type_decl` gives it a right-hand side afterwards.

The opposite matters as much. `conversion` asks whether the types
are types of constants only for a constant operand, and
`update_expr_type` reads what is under a type only for an untyped one
that is not final, because Go's `&&` stops there too.

To find such a place, build Go with a print in `resolveUnderlying`
and `unalias` (a copy of the toolchain: an overlay is refused for
files of the module cache) and compare who asks first.

### Where Go does not come back

`go/types` of Go 1.27 does not answer seven kinds of package without
instances:

- It never ends on a used type whose ring of names goes through
  parentheses (`type A (B); type B A; var x A`). The recorder does
  not ask Go (`namesRing`) and records `endless`.
- It dereferences nil in `isInterfacePtr` and `Alias.Underlying` for
  a conversion to a pointer to an alias that is still being declared
  (`type T = A; type A = [nil + (*T)(a)]V`).
- An assertion in `recordTypeAndValue` fails for a constant without a
  value (after `constant shift overflow`) that goes to a defined type
  with the invalid type under it (`var d U = 017 << 1074; type U A`).
- An assertion in `Named.Underlying` fails when the lookup of a
  selector goes through an embedded field whose type is still being
  declared (`type S struct { f int; g [T.f]int }; type T struct{ S }`:
  `T` is asked for `f` in the middle of `S`). `selector` tests that
  the type of its operand is complete, and not the types embedded in
  it.
- Its stack overflows in `validType` for two aliases, an interface
  and a struct, that hold each other with no defined type between
  them (`type T = interface{ U }; type U = struct{ y V; T }; type W
  struct{ U }; type V struct{ x *T }`). No cycle is reported for
  them, and `validType` knows only the defined types it has met.
- The assertion in `Named.Underlying` fails also for a composite
  literal without a type whose type comes from a literal of a type
  that is still being declared (`type U struct{ f [[]U{{}}]int }`,
  `type W struct{ f [map[string]W{"a": {}}]int }`). `compositeLit`
  tests that the type of the outer literal is complete, and asks
  what is under the type of the inner one before.
- It never ends on the lookup of a name that is not found in two
  structs without a name that embed each other, one behind a
  pointer, where it reports no cycle of them (`type T struct{ y U };
  type A struct{ B }; type U = struct{ A; *B }; type B = struct{ U }`
  with `var b = U{x: 1}`, or `u.x`, or a value of `U` held against
  an interface with a method). The lookup goes into a defined type
  once and has no memory of the others. Without `T` Go reports the
  cycle and the embedded fields are invalid.

Instances add five, all `stuck` through `gotypes` ("Instances"):

- It never ends on what is under a generic type that stands for an
  instance of a generic type that stands for an instance of the
  first again with other type arguments (`type B[Q, P any] C[B[Q,
  Q], P]; type C[Q, P any] B[Q, *P]; var a B[int, int]`).
- It waits for its own lock where an instance that the checker has
  let go is unpacked and the type set of a new interface asks for
  what is under that instance (`type U[P, Q any] func(interface{
  ~func() | U[Q, int]; m(P) }); type B U[string, bool]`).
- It goes on for longer than anyone waits, and then its stack would
  overflow, where an instance that the checker has let go makes a
  larger instance of the same generic type inside its expansion
  (`type B[T any] interface{ m(interface{ ~B[struct{ T }] }) }`).
- It dereferences nil in `expandMethod` for a method that an
  instance is asked for while the signature of the method is read
  (`func (U) n(x [unsafe.Sizeof(d.n)]int)` with `var d U[int]`).

The checker here goes on and answers, and says `stuck` in `Checked`
where Go panics or never ends: `gotypes` notes a question that Go's
checker has no answer for, also a walk through embedded fields that
is twice as deep as the store has types (`Walk::descend`), and
`update_expr_type` notes Go's assertion. On every recorded package
but one `stuck` is true exactly where Go panicked or was silent. The
one is Go's assertion that a defined type being declared has a
right-hand side, asked through aliases that hold each other in a
composite literal of the length of its array; the checker here walks
the aliases without end afterwards and declines the package as too
deep. Where
Go's stack overflows, `valid_type` goes down as Go does, through
`nested`, and the package is declined with `Unchecked::Deep`.

## Struct and function types

`struct_type` reads the fields in order and gives each a variable of
the kind `Field`. `Fields::names` is Go's `objset`: a second field of
one name is reported with `redeclared` and left out. An embedded
field takes the name of its type and is checked with the delayed
checks, when the type is complete: it must not be a pointer, nor a
pointer to an interface.

`func_type` opens a scope for the function, reads the types of all
parameters and results, and only then declares them, so that no type
of a signature sees a parameter of it. A parameter without a name is
a variable at the place of its type, recorded for its field
(`FileInfo::implicit`).

Go facts that the two keep:

- Go adds the tag of a field to its list also when the field is
  refused for its name, so every later tag stands one field early
  or late (`struct { a int "x"; a int "y"; b int "z" }` gives `b` the
  tag `y`). `Fields::tags` does the same, and `struct_of` of `gotypes`
  leaves out a tag without a field.
- A tag is kept from the first field that has one, with empty tags
  for the fields before: no tags at all is another struct type in
  Go's memory, not in its identity.
- An embedded field is declared by its identifier and uses it: the
  identifier is in `def` (the field) and in `use_of` (the type).
- A parameter named `_` is recorded for its identifier but is in no
  scope.
- `...T` is recorded as the type `[]T`, and the variable of a
  parameter without a name is at `T`, after the dots.
- A function type inside a function type has the outer function's
  scope as its parent, and a function type in a declaration the
  scope of the file.
- The value that a constant inherits is checked again for each
  constant, and with it the function types in it: `func_scope` has
  the scope of the last time.
- `comparableType` passes a type that it meets again as comparable.
  Only a struct that holds itself is met again, and `valid_type`
  refuses that one after the values are checked, so `type T struct {
  a T; f func() }` compared with itself names `func()` as the cause
  (`incomparable_field` of `gotypes`).

## Selectors

`selector` checks `x.f` in Go's order: a name of an imported package
before the dot ("Imports"); the operand, which may be a
type; a built-in function is refused; the type must be complete
(`is_complete`, which reports the cycle); where a type is wanted the
selector is refused, because only `p.T` of an imported package is
one; what a pointer points to must be complete too; and then
`lookup_field_or_method` of `gotypes` finds the field or the method.

- A field of a variable, or one found through a pointer, is a
  variable, and any other field a value. A field of a type is an
  error at the type (`operand for field selector`).
- A method of a value is the function without its receiver, and a
  method of a type (a method expression) a new function type whose
  first parameter is the receiver: at the place and of the package
  of the method's receiver, with the type that was written, and
  named like the receiver, or `_`, if the next parameter has a name
  ("Functions and methods").
- A name that is not found is reported with what the type has under
  the name in other letters (`lookup_any_case`): always for a field
  or method of this package, and for the `Error` of the universe
  only if the name asked is exported or differs in its first letter
  alone. A pointer to an interface has its own words. Nothing is
  reported for a type with the invalid type under it, and a name
  found twice at one depth is `ambiguous selector`.
- `FileInfo` notes the selection (the kind, the type of `x`, the
  object, the way to it and whether a pointer was followed) and the
  name as a use of the object. An expression that is checked again
  (a constant that inherits its value) keeps the last selection.
- `p.T` of an embedded field takes its name from `T`
  (`embedded_field_ident`), and the selector is then refused as a
  type.

Go also makes the type of an operand that ends invalid the invalid
type, and so does `selector`: the count of the arguments of a call
writes the types of all of them, also of the invalid ones (`unknown
type`). Every other kind of expression keeps the type that Go keeps
when it ends invalid, for the same reason.

## Composite literals

`composite_lit` is a kind of expression like the others, with one
difference: a literal inside another may leave its type out, and
then has the type of the elements around it. Go hands that type down
every expression as a hint. Here `raw_expr` has no such argument,
which every expression would pay for: `element` in `literals.rs`
checks the elements and keys of array, slice and map literals, and
for a literal it leaves the hint in `Checker::hint`, where the arm
for composite literals of `expr_internal` takes it at once. So the
hint is there for the literal that is read next and for nothing
after it. A pointer type as the hint stands for `&T{..}`.

- The type is checked first. `[...]T` is an array whose length the
  elements give (`open_array` makes it with the length -1, and
  `close_array` sets the length and records the type for the type
  expression, which nothing has read as a type). No literal is made
  of a type that is still being declared (`is_complete`).
- A struct literal is by position or by keys, as its first element
  says, and each element of the other kind is an error. By position
  every element goes to the field at its place, and too few or too
  many are reported at the closing brace. By keys a key is the name
  of a field of the struct or of a struct that it embeds
  (`lookup_field_or_method`, then the way through the embedded
  fields, which must not go through a pointer). A promoted field
  needs go1.27. `Visited` holds the ways that have a value: a field
  twice, and a field together with an embedded field around it or
  inside it, are errors.
- An array or slice literal counts its indices (`indexed_elts`). A
  key is a constant index (`index.rs`), and a key that is twice or
  past the length of the array is an error.
- A map literal wants a key for each element. A constant key must
  not be twice there (`Key` in `maplit.rs`, Go's `keyVal`).
- Any other type has no literals. The elements are still read, each
  as a value that is used, but the keys are not: nobody knows
  whether one would be the name of a field.
- `&T{..}` is the only operand of `&` that need not be a variable.

Go facts that the code keeps:

- The value of a field gets no hint: `S{f: {1}}` is `missing type
  in composite literal`. Such a literal is a value of the invalid
  type, so what its field is assigned to says nothing more.
- A key of a struct literal is not checked as an expression and so
  not recorded, but its name is a use of the field. The value is
  checked before the key is looked up.
- Go counts the indices of an array literal in 64 bits and goes on
  behind the highest number at the lowest:
  `[...]int{9223372036854775807: 1}` has the type `[0]int`.
- `keyVal` makes one number of every whole number that 64 bits hold,
  whatever kind of constant it is, so `1` and `1.0` are one key.
  A whole number past 64 bits is compared as the place where Go keeps
  it: two keys are twice there only if they share one value (the
  same constant, also behind `+` or parentheses), and `1e100` written
  twice is not. `Key::Shared` is the place of the number that the
  value of `goconstant` shares, and the values are kept alive while
  the literal is checked, so that no place is used twice.
- Keys without a known value (constants that an error left without
  one) are all one key.
- With an interface as the key type two equal constants are one key
  only if their types are identical.
- A map literal whose key is refused does not read the element of
  that key.
- The elements of a literal of a type without literals stay
  untyped in the record: nothing gives them a type.


## Functions and methods

A function or a method is a `Decl` with `Declares::Func`, numbered
like the others, so `decl_of` finds a method too. `declare_func`
follows Go's `collectObjects`: a receiver list without a field is
`method has no receiver` and the function a plain one; `init` and
`main` of package `main` must have no parameters and no results
(soft errors); `init` is in no scope but has the package scope as
its parent, and must have a body; a method is in no scope. A method
whose receiver names its base type by an identifier, and whose name
is not `_`, waits in `Checker::pending` until every file is read.
Then `associate_methods` follows the name through aliases as written,
with at most one pointer, to a defined type (Go's
`resolveBaseTypeName`), notes whether the receiver is a pointer, and
lists the method for that type in `Checker::methods`.

`obj_decl` of a type then calls `collect_methods` after `type_decl`:
a second method of one name is `already declared at` the first, the
others are added to the defined type, and a delayed check reports a
field of the struct under it that has a method's name.

`func_decl` gives the function the empty signature first, reads the
signature with the scope of the whole declaration, and writes it into
that same signature, as Go fills its `sig` in place: a use of the
function while its signature is read sees `func()`, and a method
expression of it then has no receiver (`illegal cycle in method
declaration`). The receiver is checked later (`valid_recv`): its base
type, after one pointer and aliases, must be a defined type of this
package, not made by cgo, without a pointer or an interface under it.
A body is checked later too (`func_body`, see "Statements").

A function is neither a value nor a definition on a cycle of
declarations (`valid_cycle`), and keeps its signature when it is
reached again. A cycle of one function is `invalid cycle in
declaration: f refers to itself`. In the order of the values the
functions are taken out as Go's `dependencyGraph` does: a variable
waits for what it reaches through functions, and `find_path` still
walks through them to report a cycle.

A name of a function is a value and a reference of the declaration
around it. A selector that finds a declared method checks it first,
and is a reference too. A method with a pointer receiver that the
operand cannot reach is `cannot call pointer method` or, of a type,
`invalid method expression`. The first parameter of a method
expression has the receiver's name, or `_`, if the next one has a
name.

Go's `missingMethod` checks the declarations of the methods it finds
while it asks whether a type has the methods of an interface, so an
error in a method's signature can be reported in the middle of an
assignment. The lookup of `gotypes` cannot check a declaration, so
`declare_wanted` walks the methods of the interface first, in Go's
order: each method found (Go's `lookupFieldOrMethodImpl`, which also
finds the methods of a defined pointer type and gives no method of a
pointer receiver to a value) until one is missing or of another type,
and the one in other letters where a cause is wanted. A method found
with the wrong signature is declared once more where a cause is
wanted, as Go's `objDecl` runs again on it: a cycle through it is
reported twice. Assignments,
comparisons, conversions and assertions call it before they ask; for
the first three `implements` has answered already where either type
is invalid or a type set is empty.

## Index and slice expressions

`index_expr` checks `x[i]` and `x[i, j]` in Go's order. The operand
may be a type: Go then reads the whole expression again as a type
(`var_type`), so what is inside `x` is checked twice. Otherwise the
type of `x` must be complete, and so must what a pointer points to
and the elements of a map.

- A string gives a byte (`Basic::Byte`, which writes itself `byte`)
  that is no constant, also for a constant string and index. The
  length of a constant string bounds a constant index.
- An array gives a variable where `x` is one and a value otherwise.
  A pointer to an array and a slice give variables.
- A map assigns the key to the type of its keys and gives a map
  index (`Mode::MapIndex`), which two variables share as a value and
  the value that says whether it is there (`init_vars`), as with a
  channel.
- Anything else, also a pointer to what is no array, is `cannot
  index`, and the indices are only noted (`use_expr`). Of several
  indices the second is reported and the first is read.

A type with type arguments (`T[int]`) is checked by
`instantiated_type` as Go's `instantiatedType` and `genericType`: the
version must allow go1.18, and a valid type that is not generic
is `invalid operation: T[int] (T is not a generic type)` and the
invalid type, whose type arguments are not read. An alias of the
invalid type stays the alias, as Go's `isValid` reads through it.
What a generic type gets is under "Instances".
Any other expression where a type is read (a literal, an operator,
a call, a composite literal, a slice expression) is `is not a type`,
and the expression is checked to note what it refers to.

`slice_expr` checks `x[i:j]` and `x[i:j:k]`. A string gives a string
(an untyped one a `string`, never a constant), and has no third
index. An array must be a variable, and an array or a pointer to one
gives a slice of the elements. A constant index of a string, an
array or a pointer to an array is bounded by the length plus one, a
missing first index is 0 and a missing other one the length where it
is known, and of two constant indices out of order only the first
pair is reported.

Go facts that the code keeps:

- `type T [p[0]]int` is read by the parser as a type parameter, so
  such a package is not built; the hand packages write the length in
  parentheses.
- A value of a map shared with the value that says whether it is
  there keeps its mode: an error writes it as a `map index
  expression`, as Go 1.27's `multiExpr` leaves it.
- A slice of an untyped string leaves the string untyped in the
  record: only the slice is a `string`.

## Type assertions

`type_assert` checks `x.(T)` in Go's order: the operand, which must
be a value; `x.(type)` outside a type switch is an error at the
whole expression; the type of `x` must be an interface, also through
an alias or a name; then `T` is read as the type of a variable and
must be valid and complete. An assertion to an interface is always
possible. To another type it is impossible when `T` lacks a method
of the interface (`assertion_lacks` of `gotypes`), and the error
names the first method that is missing with Go's cause
(`missing_cause`): missing, a field and not a method, wrong type,
ambiguous, or a pointer to an interface. The value is `Mode::CommaOk`
with the type `T`, so two variables may share it with the value that
says whether it holds.

Go facts that the code keeps:

- An impossible assertion still gives a value of `T`: what uses it
  is checked on.
- A struct with a field of the method's name in other letters (`M`
  for `m`) is plain `missing method m`: Go's `missingMethod` names
  what it finds in other letters only when that is a method.

## Built-in calls

`call_expr` hands a call of a built-in function to `builtin`, which
follows Go's order: `...` is refused for all of them; the arguments
are checked as values, but `make` and `new` read their own; then
their count against `Builtin::arity` of `gotypes` (Go's
`predeclaredFuncs`); then the function itself. A call that is valid
and no constant sets `Env::call_or_recv` (Go's `hasCallOrRecv`), as
a receive does: `len` and `cap` of an array are constants only if
their argument calls and receives nothing, so they ask afresh for it
and restore the question of the expression around them. The flag is
part of the declaration's `Env`, as in Go: a call in the value of
another declaration that the argument refers to does not count.

What a call gives is recorded for the function as Go's
`recordBuiltinType` does: a function type of the result and the
default types of the arguments (`record_builtin`), also for each
parenthesis around the name, and not for a call that is a constant.
A call without a result is `Mode::NoValue` and keeps the type its
operand had, which a later message may show (`have (func())`); it is
recorded with the empty tuple, which Go writes `()`.

- `append` checks its arguments with Go's `arguments` against a
  variadic function type of the slice, but for `append(b, s...)` of a
  string into what can be a `[]byte`, whose arguments are not
  assigned. The functions of `unsafe` are in "Package unsafe".
- `assignment` takes no target (`None`) for `print`, `println` and an
  untyped argument of `new`: an untyped operand gets its default type
  and nil is `use of untyped nil in argument to ...`.
- `expr.rs` has Go's `exclude` with the three sets that are asked
  (`Wanted`): a value, a value or a type (`new`), anything
  (`expr_or_type`).
- `min`, `max` and `clear` need go1.21, and `new` of a value go1.26
  (`Since`). Go checks the version of `new` after the argument, and
  only if that has no error.
- `index` returns the type of a size of `make`, the invalid type after
  an error (`Index::typ`).

Go facts that the code keeps:

- `length and capacity swapped` stands at the length, Go's
  `argList[1]`, which is the first size.
- `len` of a pointer to an array is a constant too: Go's
  `arrayPtrDeref`. Go 1.27 panics on `type U [len(new(U))]int`, whose
  pointer points to a type that is still being declared, and the
  checker says `stuck` there.
- The arguments of `min` and `max` all get the type of the result in
  the record, also the untyped ones (`update_expr_type` with `last`).
- `complex` of two untyped constants makes each a float when its
  imaginary part is zero, before it matches them.

## Statements

`func_body` runs as a delayed check (Go's `later`): the body sees the
parameters and results in the scope of the signature, `Env::results`
are the function's results and `Env::decl` its declaration, so a name of
the package that the body uses is a reference of the function and the
order of the values waits for it. `process_delayed` takes a start:
each statement checks what it put off itself before the next one, as
Go's `stmt` does with `processDelayed(top)`.

Every statement is checked. A function
with results misses its return unless `is_terminating` says its last
statement ends it; the calls of `panic` in a function with results
are noted in `Checker::panics` as Go's `isPanic` map, by file, since
the ids of expressions are those of one file's tree. `Env` holds only
the results of the function (`Env::results`), so that it stays cheap
to copy.

- An expression statement must be a call or a receive: `expr_internal`
  answers Go's `exprKind`, and a call of a built-in that is not a
  statement (Go's `predeclaredFuncs` kind) `is not used`.
- `x op= y` and `x++` run Go's `binary` on operands already checked
  (`operate` with an `Operation` without an expression); a mismatch
  then reads `x += y`, and `++` has the constant 1 as its operand.
- Assignments follow Go's `assignVars` and `initVars`: one call of
  several results on the right is spread, `v, ok` of a map index, a
  type assertion or a receive records the pair, and a count that does
  not fit is `assignment mismatch` or, after `return`, `not enough
  return values` or `too many return values`. A name on the left is
  not a use of the variable (`use_expr` with `lhs`).
- `:=` must declare at least one new name on the left (`no new
  variables`); the others are assigned. The new ones are declared at
  the end of the statement.
- A local constant or variable is declared at the end of its spec, so
  its value cannot refer to it, with `iota` and the error position of
  Go's `declStmt`.
- `Checker::used` is the set of local variables read. At the end of
  the body `usage` reports, scope by scope in the order of the source,
  each variable never read: `declared and not used: x`.
- A `return` without values in a function with named results needs
  each result in scope: a local of the same name is `result parameter
  x not in scope at return` with `inner declaration of var x int`.

## Control flow

`stmt` passes a `Ctxt` down as Go's `stmtContext` does: a loop allows
`break` and `continue`, a switch `break`, and a clause that is not the
last allows `fallthrough` as its final statement only (`stmt_list`
gives the bit to the last statement after trailing empty ones are
dropped). Each `if`, `switch`, clause, `for` and block opens a scope
recorded for its statement (`FileInfo::stmt_scope`), and `usage`
walks them.

- A condition must be a boolean: `non-boolean condition in if
  statement`. The post statement of a `for` may not declare (`cannot
  declare in post statement`), and its left side is still used.
- A switch without a tag switches on the constant `true` with the
  text `true`. The tag is assigned as a value (`switch expression`)
  and must be comparable or nil: `cannot switch on x (T is not
  comparable)`. Each case value is compared as `==` with the tag, and
  a mismatch reads `invalid case v in switch on t (cause)` at the
  case value.
- A second `default` is `multiple defaults (first at pos)`.
- Two constant case values of identical types are `duplicate case v
  in expression switch` with `previous case` at the first. The key
  is Go's: the value as `int64`, else `uint64`, else an exact
  `float64`, else its text.

## Labels

A label and a branch with a label are left to `labels` (Go's
`labels`), which runs on the body after its statements when one of
them was a label or a branch to one (`Env::has_label`, Go's
`hasLabel`, which each body starts without). A statement that is
not checked does not count: a label in a clause of a `select` that
neither sends nor receives is seen only if the body has another. It declares each label of the body in a scope of its own,
with no parent and the extent of the body, which `Info.Scopes` does
not list, and walks the blocks as Go's `blockBranches` does: a
`goto` whose label is not met yet waits for it, and a declaration of
variables between the two is `jumps over variable declaration at line
n` (the line after `//line` comments, `Files::line`). A `goto` still
waiting at the end jumps into a block or names no label. `break L`
must leave a switch or loop that `L` labels, `continue L` a loop.
The labels that nothing uses are reported last, in the order of the
source: Go's order is a map's, and the recorder sorts them so.
`is_terminating` and `has_break` take the label of the statement.

## Type switches and select

`type_switch` opens a scope for the statement and one for each
clause. The guard is `x.(type)` or `v := x.(type)`; `x` must be a
value of an interface type (`x (variable of type int) is not an
interface`), and then no case is compared with it. `case_types`
(Go's `caseTypes`) reads each case: `nil`, also in parentheses, is
checked as an expression, anything else as the type of a variable. A
type or `nil` that an earlier clause has is `duplicate case T in type
switch` with `previous case` at the whole earlier expression, and a
type that the value can never have is `impossible type switch case`
(`type_assertion` with `Assertion::Case`, which writes the operand
where an assertion writes its type).

With a name, each clause declares a variable of its own, at the place
of the name, seen from the colon of the clause on, and recorded for
the clause (`FileInfo::clause_var`). Its type is the type of the
clause if there is exactly one and it is no `nil`, and the type of
`x` otherwise, which is the invalid type when `x` is no interface.
The name itself is recorded as declaring nothing. The variables are
one for whether they are used: `v declared and not used` is reported
once, at the name, when the switch ends, and `usage` then passes
them by. `_ := x.(type)` is `no new variable on left side of :=`.

`select_stmt` opens a scope for each clause and none for the
statement. A clause sends, receives (`<-ch`, also in parentheses,
alone or as the one value of `=` or `:=`) or is the default; anything
else is `select case must be send or receive (possibly with
assignment)`, and such a clause is not checked at all, neither its
statement nor its body. The statement of a clause is checked as any
statement, in the scope of the clause, so what `v := <-ch` declares
is seen in the body.

Both allow `break`. A `fallthrough` in a type switch is `cannot
fallthrough in type switch`. A type switch ends a function as an
expression switch does, and a `select` when every clause ends it and
none breaks, so `select {}` does.

## Range

`range_stmt` checks the value first, in the scope around the
statement, and opens the scope of the statement after it: `for x :=
range x` ranges over the outer `x`. `range_key_val` gives the types
of the two variables by the type under the value's, read through a
pointer to an array: a string gives `int` and `rune`, an array or
slice `int` and its element, a map its key and element, a channel
its element, an integer the type of the value itself (from go1.22),
and a function the parameters of its yield function (from go1.23),
none, one or two. Anything else is `cannot range over x`, with a
cause for a channel that only sends, a version that is too old and a
function that is no iterator (`yielded`). A variable more than the
value gives is `range over x permits no iteration variables` or
`permits only one iteration variable`. All of these are soft.

A variable that the range gives no type, also the invalid type
itself (an alias of it is a type), is not checked at all: with `:=`
it gets the invalid type and counts as used, with `=` its expression
is not even read. With `:=` each name is a new variable, also one
that the scope around has, seen from the body on and declared after
both are made, so `for i, i := range s` is `i redeclared in this
block`. What is no name is `cannot declare s[0]`, an error of the
syntax tree, and no name at all, or only `_`, is `no new variables
on left side of :=`. With `=` the left side takes a value of the
type the range gives (`iterated`, whose expression is the left side
itself, so the error reads `cannot use i (value of type int) as
string value in assignment`).

Over an integer the value itself is what is assigned, in the context
`range clause`: an untyped constant gets the type of the variable or
its default type, and this is where `1 << 100` overflows. Without
variables it is assigned to nothing for the same reason. After `=`
the value must still be an integer: `var f float64; for f = range
10` is `cannot use iteration variable of type float64`. In a file
older than go1.22 the range is refused and the assignment without
variables still happens.

The body is a block of its own inside the scope of the statement,
and allows `break` and `continue`. A range never ends a function.

## Function literals

`func_lit` (Go's `funcLit`) checks the signature with the whole
literal as the extent of its scope, records it, and puts the body
off as `Delayed::FuncBody`, the same check as a declared function's.
The put-off body keeps the declaration it is in and the value of
`iota` there, as Go's closure keeps `check.environment`: a literal in
a constant's value can read `iota`, and what its body refers to is a
reference of the declaration, so the order of the values waits for
it. A statement runs what it put off when it ends, so a literal in a
body is checked before the next statement; one at package level when
the declaration it is in is done. `Built::FuncLit` is the node, and a
literal is no type and has no untyped value.

## Local types

`local_type` is the type case of Go's `declStmt`. The name is declared
from its own place on, so the type can refer to itself, and a later
name of the block is still undefined there. Go makes the name grey
with `push` while `typeDecl` runs; here the type gets a declaration of
its own after those of the package scope (`Checker::decls`), so that
it can be on the path and the cycles through it are found and
reported as those of the package. A value of the package that the
type refers to is a reference of the function, as `env.decl` stays.
So a local type waits for nothing, and the order of the values passes
it by, though a function that uses it refers to it, where Go's
`objMap` has no entry for it. Its methods cannot be declared, so
`collect_methods` is not asked.

## Calls of functions

`call_expr` calls a function when the type under the operand is a
function type: Go's `genericExprList` checks the arguments, Go's
`arguments` matches them with the parameters, and the result is no
value, the one result (which must be complete), or the tuple of
results as a value. A call sets `Env::call_or_recv`.

- A value of several results is refused where one value is read
  (`single_value` in `expr`, Go's `singleValue`). Where a list of
  values is read, Go's `multiExpr` spreads it: each value stands in
  for the call by a name of its own, `1st function result` and on
  (`StandIn::Result`), at the place of the call. `expr_internal`
  forgets the stand-in of an operand that a built-in function gave
  back, as Go writes the call's own expression into it.
- The only argument of a call of a function spreads too, but each
  value keeps the call itself as its expression: `cannot use g()
  (value of type int) as string value`.
- A variadic function called without `...` takes the elements of its
  last parameter for each argument from the last but one on; with
  `...` the last argument is the slice itself, and a spread call
  before `...` is `cannot use ... with 2-valued g()`. Too many or too
  few arguments are one error of three parts (`have`, `want`), the
  types written by Go's `typesSummary`: an untyped number is
  `number`, the invalid type `unknown type`.
- Go reads an index expression among the arguments first as the
  instance of a generic function, and if it is none, again: its
  errors are reported twice.
- The functions of `builtin` read their arguments with Go's
  `exprList`, which spreads a call too, and count the values, not
  the expressions.

## Deep nesting

The checker calls itself for each level of an expression and for each
constant that the one before refers to. `nested` in `deep.rs` counts
the levels: the first 128 run on the caller's stack and then a new
thread with 8 MiB of stack takes over every 2,000 levels. At 250,128
levels, or when the system gives no thread, the package is declined
with `Unchecked::Deep`. The parser stops at 100,000 levels of one
expression, so only a chain of constants gets that deep, and the two
aliases that hold each other without end ("Where Go does not come
back"). Once the package is declined for its depth, the walk of
`valid_type` (`inside` in `cycles.rs`) takes no step any more: down
aliases holding each other it comes back up level by level, and went
down again from each level into the next field, which never ended.
The test sits there and not in `nested`, where it cost 0.2% of every
check.

A level takes 480 to 1,280 bytes of stack with optimisation and up to
1,960 without. The steps that lead to themselves and so go through
`nested` are `raw_expr`, `type_expr` and each operand of
`update_expr_type`.

## Imports

`Config::importer` is Go's `Config.Importer`, as an `ImporterFrom`:
`import(&self, store, path, dir)` answers the package that a file in
`dir` imports as `path`, which must be in the same store and checked
to its end, or the words of `could not import path (words)`. It takes
`&self`, so that a `Config` stays a copy, and it is `Sync`, because a
deep check goes on in another thread. A caller checks the packages a
package imports before it and hands them out by path. An importer may
also check a package when it is asked: `import_package` forgets
which file the types were told of, because the end of a check tells
them of none, and the next declaration that is entered tells them
again (`tests/imports.rs`). Without an importer every import
fails with `Config.Importer not installed`.

- One store holds every package of a session, and one row of
  positions every file, as Go's `FileSet`: `Store::next_pos` is the
  first position that no file has, `Checker::new` puts its files
  there and moves it on, and `Checked::base` says where they stand.
  So the position of an object says which file of which package
  declares it, and an error of this package can have a part in a file
  of another (`other declaration of` after a dot import).
- What Go keeps per check is here per check too: `Imports::loaded` is
  `impMap` by path and directory, so an importer is asked once for
  each, also for a path that fails, which is reported once.
  `Imports::dots` is `dotImportMap`. `Package.imports` gets each
  package once, in the order of the specs, and not one that is
  imported as `init`.
- A package that could not be imported is stood in for by an empty
  one that is `fake`, named after the last part of the path. Nothing
  is missing in it (`undefined: q.X` is not reported) and it counts
  as used. A package that the importer gives before it is complete,
  and that is not fake, is not imported at all, without an error, as
  in Go.
- The name of an import is declared in the scope of the file at the
  place of the spec, with no scope to be seen from. A dot import puts
  the exported objects of the package into the scope of the file
  instead. Go reads those from a map, in no order, so the errors
  `X redeclared in this block` of one dot are in the order of the
  names here, and the recorder sorts Go's (`clashes` in `check.go`).
  The same holds for `already declared through import of` and
  `through dot-import of`, which `close_imports` reports once all
  files are read: by the place of the object of the package, then
  the words, then the place of the import.
- `ident` marks the dot import of a name used after the exit for
  what is no type, as Go does, and reports `use of package q not in
  selector`. `Checker::used` holds the package names that are used
  beside the local variables, and `unused_imports` runs last.
- A qualified name `q.X` is found in `select` before the operand is
  checked: `undefined: q.X`, with `(but have x)` for the first
  exported name in other letters, `name x not exported by package q`
  and then the object all the same. A type there is read by
  `selected_type` of `typexpr.rs`.
- With imports the errors about what is not exported are reachable:
  `alternative` is the search of Go's `lookupError` (a name in other
  letters, the same name unexported, a name of another package), and
  Go's `tail` gives a name of one character back whole, so `x` for
  `X` is plain missing. A struct literal by position reports
  `implicit assignment to unexported field` and adds `(type has
  unexported fields - use key:value pairs)` to `too few values`.
- A type is written with the name of its package, and with the path
  in quotes where two packages among this one and those it imports,
  directly or not, have one name (`Qualifier::Name` of `gotypes`).
  Go makes the map of those names when the first error needs it; no
  error before the imports are closed writes a type, so the answer is
  the same.
- `C` is declined by `built`, by the value of the path literal
  (`"\x43"` is `C`). So `cannot rename import "C"` is not written.

## Package unsafe

The checker knows nothing of the path `unsafe`: an importer answers
it with `Universe::unsafe_pkg` of the store, as Go's importers give
`types.Unsafe`, and without one it is `could not import unsafe`. The
objects of that package have no place, so a clash with one names no
`other declaration of`.

- `qualified` of `selector.rs` gives a function of the package as
  `Mode::Builtin` with its id, and `builtin` goes on as for any other.
  `Offsetof` reads its own argument, as `make` and `new` do
  (`reads_own`): the argument must be a selector under its
  parentheses, and only what the field is selected from is checked as
  a value. The selector is recorded all the same, as a field value
  with its type, a variable if what it selects from is one.
- `Sizeof`, `Alignof` and `Offsetof` are constants of `Config::sizes`,
  unless `has_var_size` says that the size is not one. That is Go's
  `hasVarSize`: a defined type that is being declared still is
  reported as a cycle (`on_the_path` of `cycles.rs`) and has no
  constant size, and neither has a type parameter nor the type
  `_simd` of a package at the path `simd`. Then the call is a value
  and is recorded like a call of any built-in function. A defined
  type without a right-hand side, `error` or `comparable`, has a
  constant size.
- Go keeps the answer with each defined type it walks through, also
  with one of another package, so the answer of the package that
  declares a type holds for those that import it: `Store::var_sizes`
  of `gotypes`. A type of this package is put on the path of its
  declaration while its fields are walked; a type of another package
  has no declaration here and is kept in a list for the walk
  (`foreign`), which is what Go's path of objects holds for it.
- A defined type that is found to hold a value of itself is invalid
  from then on (`holds_no` of `cycles.rs`), but when something asked
  for the type under it before, an array length with a literal of a
  struct that embeds it for one, the struct stays under it. Go's
  `hasVarSize` walks the invalid right-hand side and calls the size
  constant, and `Sizeof` and `Alignof` then follow the struct into
  itself until the stack overflows. `holds_no` notes
  `Store::recursive`, and in such a store `measured` and `offset_of`
  ask `gotypes::is_endless` before `Sizes` and decline as too deep,
  here and in a package that imports the type. `Sizeof` of an array
  without elements is 0 before Go looks at the element
  (`is_empty_array`); `Alignof` of one is endless. Before type
  parameters were built this overflowed the stack of the checker.
- `Add`, `Slice` and `String` take a length through `is_valid_index`
  with an `IndexRule`: the code, the word `length`, and for `Add` a
  constant that may be negative. `Add` and `Slice` ask for go1.17,
  `SliceData`, `String` and `StringData` for go1.20, before their
  arguments are looked at.
- `convertible_to` has the two rules of the package: a pointer or a
  `uintptr` by the type under it to `unsafe.Pointer`, and back.
  `check_embedded` refuses `unsafe.Pointer` as an embedded field, by
  the type under it, also behind a pointer.
- The pointer type is written as `unsafe.Pointer` with the qualifier
  of any other package, so with a package of the name `unsafe` at
  another path among the imports it is `"unsafe".Pointer`.

## Type parameters

Generic types can be declared and given their type arguments where
a type is written ("Instances"), and generic functions can be
declared ("Generic functions") and called ("Calls of generic
functions"). What follows is how
a declaration with type parameters is checked.

- `type_decl` puts off `valid_type_decl` first, reports the version
  the spec needs (`spec_version`: `generic type alias` at go1.23
  before `type alias` at go1.9, one error at most; `type parameter`
  at go1.18), opens the scope of the type parameters over the whole
  spec (`open_scope`, recorded as `FileInfo::spec_scope`) and reads
  the list before the right-hand side. A right-hand side that is a
  type parameter is an error and leaves the invalid type: for an
  alias only one of its own, for a defined type any.
- `collect_type_params` declares every name before it reads the
  first constraint, all seen from the start of the list, each with
  the invalid type for a constraint (`gotypes::declare_type_param`,
  `set_bound`). A blank name is in no scope. While the constraints
  are read `Env::in_tparam_list` is set, and `valid_cycle` lets a
  generic type that is reached again there pass: Go's `tparCycle`.
  `obj_decl` gives each declaration an `Env` of its own, so the mark
  ends where another declaration begins.
- `bound` reads `~T` and `A | B` as the one element of an interface
  made here (`implicit_interface`), which has a place for its
  element. Any other constraint is a type as written, and one that is
  no interface is put into an interface when the type under the type
  parameter is first asked for or at `cleanup`, whichever is first
  (`gotypes::settle_bound`, Go's `TypeParam.iface`). That interface
  has no place: `Interface::places` says which is which, and the
  type sets ask for the Go version only of one with places. So
  `[P int]` in a file before go1.18 reports the type parameter
  alone, and `[P ~int]` also `embedding interface element ~int`.
  An `interface{}` that is written as a constraint is a type of its
  own, not the one of the universe: Go writes type parameters that
  follow each other with one constraint as `[P, Q C]` when the two
  constraints are one type, and two `interface{}` are two.
- Asking for the type under a type parameter changes the store, and
  the questions of `gotypes` take `&Store`: the question notes
  `Need::Bound` and `gotypes::settled` settles the constraint and
  asks again. Every question that can meet a type parameter is asked
  through `settled` (`check_embedded`, the key of a map,
  `valid_type_decl`, and the type set of an interface that is
  computed with the checks that wait: `comparable` beside a struct
  with a field of a type parameter's type asks what is under it). A question that noted a need and was
  asked plainly leaves a stray (`Instances::take_stray`), and
  `finish` declines such a package: a wrong answer would otherwise go
  unseen.
- `cleanup` (`cleanup.rs`) walks what was made for the checker in
  the order it was made (`Instances::needs_cleanup`, Go's
  `cleaners`; the list grows while it is walked): a type parameter
  gets the interface of its constraint, a declared type what it
  stands for, an interface its type set, after which it has no
  places, and an instance is let go, so that what expands it later
  expands it without the checker. What a type set found is reported
  after each.
- A generic type without type arguments is an error wherever one is
  read: as a type by the end of `type_expr` (`declared`, Go's
  `declaredType`, which names the type with its type parameters) and
  as an operand by `non_generic` in `raw_expr` (which names the
  expression). `raw_expr` takes `generic` for the places where Go
  allows a generic operand for now: what is called, what is indexed,
  an argument, an element of a literal, the key of a map index, the
  value of a send (`generic_expr`), and a name that is only marked
  used. A conversion asks itself, and when the type is generic the
  operand keeps the type as its expression and gets the invalid
  type: `f(1, T(2))` reports the extra argument at `T`, and its
  types are `unknown type`.
- `T[int]` is read by `instantiated_type` ("Instances").
- A type parameter cannot be an embedded field (`check_embedded`,
  with Go's other error code), a term of a union or what `~` is put
  before (`term_type`), the key of a map without `comparable` in its
  constraint (`missing comparable constraint`), or a constraint
  (`collect_type_params`). `valid_var_type` has nothing to check for
  one.
- A constraint of another package, a defined type whose type set is
  no method set, needs go1.18 in the file that uses it: as the
  right-hand side of a type declaration it is `using type constraint
  q.C` (`valid_type_decl`), unless the declaration has reported a
  version already, and as an element of an interface `embedding
  constraint interface q.C`, with the element left out
  (`Found::Constraint`; the watch of `gotypes` knows the package
  that is read). Both were missing before type parameters were
  built, since a dependency can have a newer file version than the
  package.
- `strip_annotations` takes the subscript digits U+2080 to U+2089
  out of every message, as Go does to hide the numbers it can write
  after type parameters, also where the source wrote the digits in a
  literal. Go strips only if that makes the message shorter, and in
  the stripped one a byte that is no UTF-8 has become three. So the
  bytes that are no UTF-8 must be counted apart from U+FFFD that the
  source wrote, which the value of a string constant with such a
  byte has: `expr_text` and `source_text` write `NOT_UTF8` for them
  and note it in `Checker::not_utf8`, and `handle` turns them into
  U+FFFD.

## Instances

`T[int]` where a type is read makes the instance of the generic
defined type `T`, as Go's `instantiatedType`: the version is asked
(`type instantiation` needs go1.18), a generic alias of the invalid
type is the type itself, a type that is not generic is an error,
every type argument is read (`typeList`) and an invalid one makes
the type invalid. `instantiated` then makes the instance in the
context of the checker (`gotypes::instance`), which finds one that
was made of the same type with identical arguments again, and puts
`Delayed::Instance` off.

- The instance is not expanded where it is made: the generic type
  may be half declared, and `type T[P any] struct{ f *T[*P] }` would
  never end. It gets its right-hand side when it is unpacked and
  what is under it when that is asked (`gotypes::unpack`,
  `gotypes::expand`), as in Go. A plain question of `gotypes` about
  a type that leads to an instance without an underlying type
  answers without it and notes the need; `gotypes::settled` expands
  and asks again. So every question of the checker that can meet an
  instance is asked through `settled`: the functions of `ask.rs`
  take `&mut Store` and do, a function with several questions of
  `gotypes` wraps them in one `settled` (`converts`, `unmet_cause`,
  `incomparable_field`, `may_convert`, the sizes), and a function that asks takes
  `&mut Checker`. A question that was asked plainly and needed an
  instance leaves a stray, and `finish` declines the package
  (`take_stray`); an expansion that goes too deep declines it as
  `Deep` (`take_deep`), unless the types are stuck: expansions that
  each make the next never end in Go (see `gotypes`). `decline`
  drops a `Deep` altogether once the types are stuck, because Go
  hung or panicked before it got as deep.
- A lookup can find a method of an instance before the checker has
  read the declaration of the method of the generic type, from
  which the instance makes its own. Go's `expandMethod` checks that
  declaration inside the lookup. `gotypes` ends the question and
  notes the method; the lookups of `ask.rs` check its declaration
  (`obj_decl`) and ask again, so errors and cycles come in Go's
  order, also for two embedded instances that both have the method.
  `declare_wanted` looks each method up that way before
  `implements` or an assertion asks. A method that is asked for
  while its own signature is read has no receiver yet: Go panics
  there, and the types are stuck. In this slice only a method with
  a plain receiver, `func (T) m()` for a generic `T`, is joined to
  a generic type; its receiver is the invalid type, and the method
  of an instance has the instance for a receiver all the same.
- `check_instance` runs with the checks that wait, in the file of
  the index expression: it records the instance for the name of the
  generic type (`FileInfo::instance`, Go's `Info.Instances`; a
  generic type in parentheses never gets here, it is `cannot use
  generic type T without instantiation` where it is read),
  unpacks the instance, as Go's `TypeParams` does, reports type
  arguments that are too few or too many at the expression, and
  else asks `gotypes::verify` whether each satisfies its constraint.
  The first that does not is a soft error at that argument with the
  cause of `unmet_cause`. A file before go1.20 asks with `early`,
  where a type that is comparable only by the newer rule is `T to
  satisfy comparable requires go1.20 or later`. An instance with
  the wrong number of arguments is an instance all the same, with
  the invalid type under it.
- `index_expr` makes an instance a type operand again when `e` reads
  as a valid type, so `T[int](x)` is a conversion, and `new_target`
  asks what is under the type of a value that is assigned, which
  expands it there.
- A method is declared for no instance: `collect_recv` follows the
  aliases from the receiver type through any number of pointers
  (`unpointer`), and an alias that stands for an instance is `cannot
  define new methods on instantiated type T[int]` with the invalid
  type for the receiver (`not_instantiated`). `T[int]` written as
  the receiver itself is Go's receiver with type parameters:
  `receiver type parameter int must be an identifier`.
- `valid_type` (`validtype.rs`) keeps Go's two lists: `nest`, the
  types whose values hold the type that is looked at, and `path`,
  every defined type on the way. A type that is identical to one in
  `nest` holds itself: the generic type of the first on the cycle
  gets the invalid type for its right-hand side, and the cycle is
  reported from `path`. A type parameter stands for the type
  argument of the innermost instance of `nest`, which is looked at
  with the nest as it was outside that instance. An instance is
  unpacked on the way. The two lists live in the checker
  (`Checker::walk`, a `Walk`), so that a declaration allocates
  nothing for them, and a type whose right-hand side holds no
  values of another type (`holds_values`) gets no place in them. The
  walk starts at what the declared name stands for with aliases
  followed, so `type V = G[int]` walks the instance once more: Go
  reports there a type that holds itself behind a ring of another
  type, which the walk from the ring itself never reaches.
- A cycle can go through instances, which have no declaration:
  `Member` of `cycles.rs` is a declaration or an instance, and a
  report names an instance with its type arguments at the place
  where it was asked for (`Instance::pos`). `is_complete` never
  meets an instance on the path of the declarations, because each
  has a type name of its own in Go. `has_var_size` puts the
  instance itself on its path and walks the right-hand side with
  the arguments in place (`walked`): `type S struct{ a
  [unsafe.Sizeof(G[S]{})]int }` is `invalid recursive type S`, `S
  refers to G[S]`, `G[S] refers to S`.
- `mono.rs` is Go's check that the instances of a package end: each
  type argument that names a type parameter of the package is an
  edge to the type parameter it is given to, of weight 1 when the
  argument wraps the parameter in a type (`assign`, noted by
  `check_instance` after `verify` passed). A ring with weight is
  `instantiation cycle`, reported at the type parameter with one
  line for each edge, and only in a package without any error
  (`monomorph`, after the unused imports). Go's vertices for
  defined types are for types declared in generic functions ("Calls
  of generic functions").
- An instance of a generic alias is made at once (`instantiated`,
  `new_alias` of `gotypes`): Go puts the type arguments into the
  right-hand side of the alias where the instance is written, so
  the instance is an alias of the result and nothing is unpacked
  later. Go first writes the alias and the type arguments for the
  hash of the instance (`hashes`), and panics there on an alias
  whose right-hand side is not read yet (`type T[P any, Q T[int]] =
  P`): the types are stuck. Writing an interface for a hash computes
  its type set: its errors come earlier than they would, and a
  defined type that the interface embeds has its underlying type
  from then on, also when Go finds later that a value of it holds
  itself (`type A struct{ z A }; type V[P, Q any] = interface{ A };
  var _ V[int]` leaves `A` a struct). Then Go counts the type
  arguments, for an alias at once and not with the delayed checks:
  a wrong count is reported where the instance is written, and the
  type is invalid. The delayed check (`check_instance`) notes the
  instance, verifies the constraints and tells `mono` as for a
  defined type; the generic type of either kind is `origin`.

## Generic functions

`declare_func` asks of the type parameter list what Go's
`collectObjects` does: `func init must have no type parameters`
(and `main`), soft, and go1.18 for any other function.
`signature` gets the function's own signature for an owner: it opens
the scope of the list inside the scope of the function, reads the
list (`collect_type_params`, as for a type) before the parameters,
and the signature keeps the type parameters. A generic function
without a body is `generic function is missing function body`.

In the body a value can have the type of a type parameter. Go asks
most questions about such a value of every type in the type set of
the constraint. `ask.rs` has the three ways Go does it:

- `specific` is the terms of the type set (Go's `typeset` and
  `TypeParam.is`). A set without specific types, all types or none,
  is asked once with no type, as Go calls its function once with
  nil; `unders` gives what is under each (Go's `underIs`).
- `common_under` is the one underlying type that all share (Go's
  `commonUnder`), and `common_under_if` the same where each must fit
  a condition, which names the first type that does not. For a type
  that is no type parameter all of these are what is under it, and
  answer without a walk.
- A type parameter itself has an interface under it, so `under`
  alone says "interface": every place that used to match on what is
  under a type asks one of the above where Go does.

Where the rules stand:

- `assignable` (`assign.rs`) is Go's `assignableTo` with its last
  three cases: a value of a type that is no name goes to a type
  parameter if it goes to every type of its set, a value of a type
  parameter to a type that is no name if every type of its set does,
  and untyped nil to a type parameter whose types all have nil. Go
  hands one `cause` down these loops and each failure writes it or
  leaves it, so the cause that is shown can be an older one: the
  loops here write into one string the same way (`each_term`).
- `convertible_to` (`conversion.rs`) loops over the terms of either
  side or both and writes `cannot convert X (in P) to type Y (in
  Q)`. A constant converted to a type parameter must fit every type
  of the set (`const_to_param`: `P does not contain specific types`,
  `constant 300 overflows byte (in P)`), and the result is a value
  that is no constant.
- An untyped operand that meets a type parameter (`implicit` in
  `untyped.rs`) must fit every type of the set and takes the type
  parameter; a constant stays a constant of that type in the record.
  The error names the type parameter, not what is under it.
- Operators ask `all_basic` and `is_basic` of `gotypes`, which
  answer for a type set already. A comparison of what cannot be
  compared says `type parameter P cannot use operator ==`, or
  `incomparable types in type set` or `empty type set`.
- `<-x`, a send, `*x`, a call of `x`, a composite literal of `P`, a
  range and `make` want one underlying type: `cannot receive from x:
  no specific channel type`, `pointers of x must have identical base
  types`, `invalid composite literal type P (no common underlying
  type)`, `cannot call x: T is not a function`.
- `x[i]` (`elements_of_each` in `indexset.rs`) wants every type of
  the set to have elements of one type, all maps with one key type or
  no map, and bounds a constant index by the shortest array, unless
  the first type has no length, as Go's loop leaves it. `x[i:j]`
  (`sliced_as`) wants one underlying type but takes `string` beside
  `[]byte`; after `have different underlying types` Go still goes on
  with a string if it met one.
- `len`, `cap`, `clear`, `close` and `delete` ask each type of the
  set (`builtins.rs`); `append` and `copy` want the slices to share
  an element type, with a string for bytes (`slice_elem`,
  `bytes_from`); `real`, `imag` and `complex` of a type parameter
  give a new type parameter of the same name whose constraint is the
  union of the results (`apply` in `numbers.rs`, Go's
  `applyTypeFunc`), after the soft error that names go.dev/issue/50937.
- A type assertion and a type switch refuse a value of a type
  parameter (`cannot use type assertion on type parameter value`),
  and a field or method of a pointer to one is `is pointer to type
  parameter, not type parameter`.
- An operand is written `x (variable of type P constrained by C)`,
  with ` with empty type set` only when the set is computed already
  and empty (`has_empty_type_set` of `gotypes`, which computes
  nothing).

## Calls of generic functions

A generic function is an operand that only a few places allow
(`generic_expr`): what is called or indexed, and an argument. Anywhere
else `non_generic` instantiates it from the function type it is
assigned to, if there is one, and else reports `cannot use generic
function F without instantiation`. What a value goes to travels as
an `Aim`, the type and the words for it (`Desc`: the name of a
variable, `result variable`, the expression on the left,
`conversion` or the context of `assignment`, written for an error
only); a generic function turns it into a `Target`, the signature
that `new_target` finds. `expr_to` takes the aim on a path of its
own (`targeted_expr`), so that `raw_expr` stays as small as before.

- `func_inst` (Go's `funcInst`) reads the type arguments that an
  index expression writes: too many is `got 2 type arguments but
  want 1` at the first extra one; too few are inferred from the
  target as a call the other way round (a parameter of the function
  type without its type parameters, an argument of the target's
  type), which needs go1.21 (`implicitly instantiated function in
  assignment`, `partially instantiated function in assignment`).
  Among the arguments of a call too few are handed on to the call
  from go1.21.
- A call (`func_call`) instantiates at once when every type argument
  is written, and else infers in `infer_arguments`: the type
  parameters of the callee and of each generic argument are renamed
  first (`gotypes::rename_tparams`, Go's `renameTParams`), the
  arguments are matched with the parameters with them in place, and
  `gotypes::infer` finds the rest. A failed inference is `in call to
  f, ...` at the argument it names or at the call, and no argument
  is assigned then. Go 1.18 is asked of every call of a generic
  function, as `function instantiation` or `implicit function
  instantiation`, and go1.21 of a generic argument.
- The instance is recorded for the name of the function
  (`Info.Instances`; Go panics where the expression has none, and the
  types are stuck), and the callee is recorded again with the
  instantiated type. Whether the type arguments satisfy their
  constraints is checked later (`Delayed::Signature`), a soft error
  at the type argument written, or at the call, after which `mono`
  hears of them.
- A result type that still has type parameters, after an inference
  that left some unknown, makes the result invalid.
- A renamed type parameter has no checker (`TypeParam::checked` of
  `gotypes`, Go's `NewTypeParam`), and Go computes the type set of
  its constraint with none when it first asks what is under it. In
  a file before go1.18 an inference that reaches the constraint
  first so leaves out `embedding interface element ~int` and keeps
  the terms, where the body of the function, checked later, would
  have had them dropped.
- `mono.rs` has Go's vertices for defined types declared inside a
  generic function (`local_named_vertex`): an edge from each type
  parameter of the functions around it, declared before it, to the
  local type, so `func f[P any]() { type L []P; f[L]() }` is an
  `instantiation cycle` with `L implicitly parameterized by P`.

## Receivers with type arguments

`func (r *T[P, Q]) m()` declares the type parameters `P` and `Q`
(`recv.rs`, Go's `collectRecv`). The order is Go's, and each step
can be seen in an error or a record:

- Every index that is no name is `receiver type parameter X must be
  an identifier`, first; a type parameter `_` stands for it, which Go
  records for a name that is in no file (`blank_param`).
- The base type is read before any type parameter is declared, so
  `func (T[T]) m()` reads the type `T`; `generic_type` reports what
  is no generic type and an alias (`cannot define new methods on
  generic alias type`), and the receiver type is invalid then.
- The type parameters are declared from the start of the signature
  on, after the method's name, and recorded as a definition, a use
  and a type. A receiver named like one of them is `redeclared`.
- If they are as many as the base type has, each gets the bound of
  the base type's parameter at its place, with the base type's
  parameters in it renamed (`gotypes::substitute`), and `mono` maps
  it to that parameter (`record_canon`), so an instance a method
  writes of its own type is an edge of the base type's graph. Else
  `receiver declares 2 type parameters, but receiver base type
  declares 1` at the base, and the instance is made all the same.
- The instance of the base type with them is the receiver type,
  recorded in `Info.Instances` for the base's name and for each
  expression inside parentheses and the pointer.

## Generic methods

A method may have type parameters of its own since Go 1.27
(`func (T) m[P any]()`); before, `generic method requires go1.27`
at the first of them (`own_type_params` in `tparams.rs`, Go's
resolver). Most of it was
there before the decline went: the signature and the body are those
of a generic function, and calls, values and expressions of the
method go through `funcinst.rs` and `funcargs.rs` as for a function.
What is the method's own:

- A method of an instance gets new type parameters when gotypes
  substitutes the receiver's (its substitution's `fresh`), so the methods of
  two instances have distinct ones. Each new one is noted for the
  checker at work (`Instances::note_canon`), and `mono::assign` takes
  the notes into its `canon`, so `K[P]{}.M[*T]` inside a method of
  `K[T]` closes a ring: Go's `recordCanon` in `subst`.
- The instance noted in `Info.Instances` for a method value has the
  receiver the selection dropped, and for a method expression the
  first parameter as receiver and not among the parameters
  (`noted_type` in `funcinst.rs`, Go's `recordInstance`,
  go.dev/issue/79657).
- The text of a method expression's selection writes the type
  parameters before the receiver: `method expr (T) m[P any](T, x P)
  P` (`gotypes::selection_string`).
- A generic method never has the type of an interface's method, so
  a type with one does not implement it (`wrong type for method m`,
  gotypes's unifier already asked for no type parameters).

## Positions

Every file has its own positions from 1. `Files::lift` moves a
position of a file into one range for the package, as Go's `FileSet`
does, and `Files::position` writes it as `name:line:column` with the
`//line` comments applied, for the one message that names a place
(`extra init expr at`). An `Error` has the position and the reach of
the syntax (`start`, `end`), as gopls reads them from Go's error.
While a value that a constant inherits is checked, every error is at
the constant (`Env::errpos`), and so is every part of an error of
several parts.

## Interface types

`interface_type` makes the interface before it reads the elements,
so that a method can name the type it is in. A method is a function
with a receiver: a variable without a name of the defined type, if
the interface is the right-hand side of a type definition (also in
parentheses), and of the interface itself otherwise. Only
`defined_type` hands the name of the declaration down, and only
through parentheses to an interface type, so `type_expr` and every
other kind of type know nothing of it. The receiver is read from the
name again for each method, after the signature of that method is
checked, as Go reads `def.typ`: a cycle found meanwhile makes the
name invalid, and that method and the ones after it get the
interface. The name of an alias declaration is never a defined type.
An element without a name is a type or a union (`parse_union`).
`fill_interface` of `gotypes` then sorts the methods and completes
the interface.

Go computes the type set of an interface when something first asks
for it, and reports then what is wrong with it: a method twice, an
element that the Go version does not have, a union with too many
terms. The delayed check `TypeSet` asks for every interface, but
identity, assignability and comparison ask before, in the middle of
a declaration. `gotypes` computes the set at the same moments, since
the checker asks its questions in Go's order, and notes what it found
in a list (`Watch`, `Found`). `settle` reports the list. It runs
before anything else can be observed: before an error is reported
(`report`), before a check is put off (`later`), before each delayed
check, before `obj_decl` enters another declaration and when it
comes back from one (`resume`). `Checker::enter` does not settle: its
caller has. So the errors of a type set stand where Go has them, and
no function between the question and its answer has to hand them up.
`settle` is a flag read in the caller and a call only when something
was found, since it runs for every declaration and error.

The Go version that decides is the one of the file in which the set
is first asked for, not the one where the interface is written:
`watch` tells `gotypes` whether elements that are no interfaces are
allowed. It runs when a declaration is entered or left and tells
only when the file is another one than last time (`Checker::told`).
`init_versions` forgets that file, because the files entered before
it had no version yet, and `finish` turns the watch off, so a store
notes nothing once its check is over.

Go facts that the code keeps:

- An interface inside itself through another one (`type H interface
  { J; a() }`, `type J interface { H; b() }`) sees the set of the one
  that is being computed as empty. So which of the two is asked first
  decides what each ends as, and `assignable_to` must ask
  `identical` before it looks whether a type has a name, as Go does:
  the comparison of two interfaces computes both sets.
- A method that an embedded interface brings a second time is not an
  error by itself: Go checks later whether the two have identical
  types, and before go1.14 it is an error in any case
  (`Delayed::Overlap`). The same method coming twice (two embedded
  interfaces that embed a third) goes the same way. The Go version of
  that later check is the one of the file where the set was computed.
- The type of the name being defined is read anew for each method. A
  cycle that is no valid one, found while the parameters of a method
  were checked, makes the name's type invalid, and that method and
  the ones after it have the interface for a receiver.
- The methods are kept sorted by name, with both of two methods of
  one name, and the type set reports the second in that order.
- A union of one term without `~` is the type itself. Go records a
  union type for every `~T` and for the terms up to each `|`: they
  are parts of one list of terms here. At the 101st term Go reports
  and the whole union is the invalid type, but the unions up to the
  100th term are recorded.
- The terms are checked when all types are complete (`check_terms`),
  in a message a term is written with the path of its package
  (`p.T`), where types are written with the name.
- `validType` looks into the embedded types of an interface and the
  terms of a union (`cycles.rs`).
- Two aliases whose right-hand sides are still being read are
  identical to each other in Go (both are nil), and one of them is
  identical to nothing else. `gotypes` answers so.

## Go versions

`Config::go_version` is the version of the package and a `//go:build`
line can ask for another one for its file (`version.rs`, with Go's
rule that a line which asks for less than go1.21 gets go1.21). `Lang`
says what a
file allows, and the checks so far are the number literals of go1.13,
the predeclared `any` and `comparable` of go1.18, `min`, `max` and
`clear` of go1.21, a range over an integer of go1.22 and over a
function of go1.23, `new` of a value of go1.26, an element of an
interface that is no interface (go1.18) and a method that two
embedded interfaces both bring (go1.14). A version newer than go1.27
is an error, as in Go.

## Differences from Go

- A package outside the slice is declined instead of checked.
- A package on which Go panics or never ends gets an answer, with
  `Checked::stuck` once a question is asked that Go has no answer
  for. One on which Go's stack overflows is declined.
- A struct type with a tag that is no UTF-8 is declined: the names
  of the store are texts. Go keeps the bytes.
- An interface type with more than 12 methods of which two have one
  name is declined (`sortable` in `built.rs`). Go sorts the methods
  with a sort that keeps the order of equal names only up to 12
  elements, and which of the two it reports as the duplicate follows
  from that order. A port of Go's `pdqsort` would lift this.
- Nesting past 250,128 levels is declined, where Go goes on until its
  stack of one gigabyte is full.
- Go's `mayConvert` ends with a test that neither operand is a
  pointer. Only nil and pairs of typed operands reach it, and both
  have their answer before, so it is not written.
- A long chain of string concatenations is checked in linear time. Go
  takes quadratic time: 1.3 seconds for 10,000 pieces.
- A package with a byte that is no UTF-8 in a literal shows U+FDD0,
  which no text is written with, as U+FFFD in its messages
  (`NOT_UTF8`).

## Left out until something can reach it

These parts of the Go functions above cannot be reached with what is
built. They are not written, because nothing could prove them: each
was a deliberate break that no recorded package noticed.

- `interfaceType`: `interface methods cannot have type parameters`
  and `is not a method signature`. The parser gives a method a
  function type without type parameters. A tree that is otherwise is
  declined.
- `op`: the error for an operator that Go's tables do not have, which
  the parser does not make.
- `assignment`: the error for an operand that is no value, which
  `expr` refuses before, and the target without a type, which is the
  blank name of an assignment statement.
- `multiExpr`'s `err value of (comma, err) expression`, which a call
  of cgo gives, and cgo needs an import.
- `initVar`: making the operand invalid after `use of untyped nil`.
  Only the two variables of a value received with `, ok` read the
  operand afterwards, and that value is never nil.
- `arityMatch`: `missing type or init expr`. The parser gives a
  variable without a value a type, a bad one if none is written.
- `structType` and `embeddedFieldIdent`: `embedded field type has no
  name`. The parser gives an embedded field an identifier, a
  selector, either with type arguments, or a pointer to one of them,
  and the blank name where none is written. Such a tree is declined.
- `selector`: the names of cgo.
- `typInternal`: `used as type` for a selector with no value. No
  selector is one: a function of `unsafe` is a built-in, `is not a
  type`.
- `collectObjects`: `cannot rename import "C"`.
- `instantiatedIdent`: its panic for what is neither a name nor a
  selector. Only a parenthesized generic function gets there, and Go
  reports `cannot use generic function without instantiation` for
  it first.
- `errorUnusedPkg`: the import whose name is empty. A package without
  a name is not imported, and the empty one that stands for a path
  without a last part counts as used.
- `compositeLit`: `cannot assign` for an element that is no value,
  which `expr` refuses before; and the `...` of an array length with a type, which the parser
  does not make.
- `rangeStmt`: the third iteration variable and the constant length
  of an array, which only the compiler's copy of the checker has, and
  with the latter the reset of `hasCallOrRecv`, which nothing reads
  before the next `len` resets it itself.
- `sliceExpr`: `2nd and 3rd index required in 3-index slice`. The parser puts a
  bad expression where one of the two is missing.
- `typInternal`'s errors for a key with a value and
  for `...`, which the parser puts nowhere a type is read. Such a
  tree is declined.
- `tag`: a tag that is no string. The parser reads only a string
  there.
- `collectParams`: `can only use ... with final parameter in list`,
  the anonymous parameter of a list with names, and `list contains
  both named and anonymous parameters`. The parser puts a bad
  expression where `...` is misplaced and gives every parameter of a
  mixed list a name. Such a tree is declined.
- `operandString`: the words for a generic type. A generic operand
  is instantiated or reported before any message writes it.
- `cycleError`: `invalid cycle in declaration: a refers to itself`
  for one constant or variable alone. `validCycle` leaves those to
  the order of the values; only a function reaches it.
- `objDecl`: the test that a constant or a variable reached again
  has no type. `ident` asks only for one without a type.

`composite_kind` in `operand.rs` and `object_kind` in `ident.rs` keep
Go's whole tables, though not every kind occurs.

## Go facts that the code keeps

- The overflow of a constant shift is reported at the operator of the
  shift only where the operation has an expression: for `x <<= y`
  Go's `shift` asks `opPos` of an operand without one and gets no
  place.
- `representableConst` rounds the value into the operand before it
  finds that the value is out of range, so the error of
  `int(3.4e38)`-like conversions shows the rounded number
  (`const_converted`, `representable_const` with `Err(Some(..))`).
- `initConst` says nothing when the operand or the declared type is
  invalid, and the constant keeps an unknown value.
- A constant reached again while it is checked gets the invalid type
  without an error. `initOrder` reports the cycle later, from the
  references that `ident` noted.
- `extra init expr at` names the place of the spec that the values
  are inherited from, which can be in another file.
- `//line :7` without a file name gives the empty name, so the place
  is written as the line alone.
- The end of an error can lie past the end of the file, where an
  expression is missing.
- An operand's expression is compared with the text of its value byte
  for byte, before bytes that are no UTF-8 are shown as U+FFFD
  (`says` in `operand.rs`).
- After the first error, Go drops every error whose message has
  `invalid operand` or `invalid type` in it after its start, also
  when the words come from a string of the source.
- A comparison with nil whose other operand has no nil can only be
  `nil == nil`, as Go's own comment says.
- A literal of more than 10,000 bytes is `excessively long`, and an
  untyped integer of more than 512 bits overflows.
- `var a, b T` checks the type `T` once for each name, so an error in
  it is reported twice. `var a, b T = x` checks it once.
- A variable named `init`, or `main` in package `main`, is refused by
  the scope and has no declaration, but a group still lists it, gives
  it a type and names it in the order of the values.
- A value that does not implement the interface it is assigned to has
  the code `InvalidIfaceAssign`. Every other refusal of
  `assignableTo` has `IncompatibleAssign`.
- `iota` in the value of a variable is an error also when a constant
  declaration is being checked around it: `objDecl` starts every
  declaration without `iota`.
- A variable that refers to itself keeps a declared type (`var a int
  = a`), and gets the invalid type without one. Either way the cycle
  is reported with the order of the values.

- An operand with a type that is an alias of the invalid type is not
  invalid itself. `isValid` reads through the alias: such a value is
  assignable to anything, a comparison with it says nothing, and the
  text of the operand ends in ` with invalid type`, which makes Go
  drop the error as one that follows another.
- `[...]T` outside a composite literal is an error, and the element
  type is still checked.
- A name that is no constant is refused as the length of an array
  before it is checked, with other words for a name that nothing
  declares.
- The keys of a map are tested for being comparable when every
  declaration is checked, so `map[T]int` inside the declaration of
  `T` is judged by what `T` ends as.
- A value received from a channel in a declaration with two names has
  a tuple as its recorded type (`recordCommaOkTypes`), with two local
  variables without names.
- `[]byte(s)` asks for elements whose kind is `uint8` or `int32`:
  `byte` and `rune` are their own basic types in the table.

## Function bodies left out

`Config::ignore_func_bodies` is Go's `IgnoreFuncBodies`, for a
package that is only imported: no body of a function or a function
literal is checked (`funcs.rs`, `literals.rs`; the literal still has
its type) and unused imports are not reported (`imports.rs`), since
most uses are in bodies. Nothing in a body is then recorded, and the
init order has no dependencies through bodies.

## Not here yet

cgo.
