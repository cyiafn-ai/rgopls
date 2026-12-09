# crates/gocheck/src

The files follow Go's `go/types` at Go 1.27, and each names the Go
functions it is. Everything outside `checker.rs` is a function that
takes the `Checker`, because a type has one `impl` block here.

- `lib.rs` declares the modules and names what the crate offers.
- `checker.rs` is `check`, `Config`, `Checked` and the `Checker` with
  its `Env`, `Decl`, `Declares` and `Group`: Go's `Checker`,
  `checkFiles` and `initFiles`. It is near the limit of 500 lines:
  what a slice adds goes elsewhere.
- `built.rs` is `Unchecked`, why a package gets no answer, `built`,
  the rule on the syntax that decides it, and `Built`, an expression
  by its kind as far as the kind is checked.
- `source.rs` is `Source`, a file as the checker takes it, and
  `Files`, the positions of all files in one range and their text
  with `//line` comments applied.
- `version.rs` is `Lang` and `Since`, what a Go version allows, the
  version a `//go:build` line asks for and the version a file gets.
- `resolve.rs` declares the constants, the variables and the types
  of the package scope: Go's `collectObjects`, `arityMatch` and
  `declarePkgObj`.
- `scope.rs` declares an object in a scope and reports a name that
  is declared twice: Go's `declare`.
- `decl.rs` checks a declaration, also from the middle of another:
  Go's `packageObjects`, `objDecl`, `constDecl`, `varDecl`,
  `typeDecl` and `cleanup`.
- `delayed.rs` is `Delayed`, a check that waits until every
  declaration is checked, and Go's `processDelayed`.
- `cycles.rs` is the declarations that lead back to themselves: Go's
  `directCycles`, `validCycle`, `cycleError`, `isComplete` and
  `validType`.
- `initorder.rs` is `InitOrder`, the order in which the variables get
  their values, and reports values that refer to themselves: Go's
  `initOrder`, `findPath` and `reportCycle`.
- `expr.rs` is `raw_expr`, `expr`, `expr_or_type`, literals and `*x`.
- `ident.rs` is a name as an operand or as a type: Go's `ident`, and
  `use`.
- `typexpr.rs` is a type as written: Go's `typ`, `varType`,
  `typInternal` and `arrayLength`, and `non_generic`, the question
  of Go's `isGeneric`.
- `structs.rs` is a struct type as written: Go's `structType`,
  `embeddedFieldIdent`, `declareInSet` and `tag`.
- `signature.rs` is a function type as written: Go's `funcType`,
  `collectParams` and `declareParams`.
- `unary.rs` and `binary.rs` are the operators, `comparison.rs` the
  comparisons and `shift.rs` the shifts.
- `call.rs` is a call: a conversion, the error for what is no
  function, or the reason to decline. `conversion.rs` is Go's `conversion` and `convertibleTo`.
- `constant.rs` is whether a constant fits a type, its rounded value
  and the overflow of an operation: Go's `const.go`.
- `untyped.rs` gives untyped operands their types: Go's
  `updateExprType`, `implicitTypeAndValue` and `convertUntyped`.
- `assign.rs` is Go's `assignableTo`, `assignment`, `initConst`,
  `initVar` and `initVars`, and `new_target`, the question of Go's
  `newTarget`.
- `operand.rs` is `Operand`, `Mode` and the text of an operand in a
  message: Go's `operandString`.
- `report.rs` is `Error`, `Span` and how an error is reported: Go's
  `error_.report` and `handleError`.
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
(the variable of a parameter without a name, Go's `Info.Implicits`)
and `func_scope` (the scope of a function type, Go's `Info.Scopes`).
It reads
the tree of its file, which the caller keeps. A constant has its value
in the store (`Objects::value`). `Checked::init_order` is Go's
`Info.InitOrder`: each step is an `Initializer`, the variables that
get a value, the file of the value and the value as written.
`Checked::stuck` says that Go's checker does not answer this package
(see "Where Go does not come back").

## What is checked so far

`built` allows files whose declarations are `const`, `var` and `type`
declarations without type parameters and whose expressions are names,
literals, parentheses, operators with one or two operands, `*x`,
calls, and the types `[N]T`, `[]T`, `map[K]V`, channels, struct types
and function types. A call must convert: a call of a built-in
function or of a value of a function type is declined while it is
checked, and so is a struct type with a tag that is no UTF-8.
Anything else (an interface type, a selector, a composite literal, a
type parameter) is `Unchecked`, so no answer is ever half right. The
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
variable of the group the same references. No function is built, so
the one value of a group is always too few: `init_vars` checks it and
reports Go's `assignment mismatch`.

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
  type is still being declared.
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

- `new_target` (Go's `newTarget`, which looks for a function type to
  infer from) asks what is under the type a value goes to: in
  `assignment` after the untyped operand has its type, in `var_decl`
  for one variable with a declared type before the value is checked,
  and in a conversion before its argument is checked.
- `non_generic` (Go's `isGeneric`) asks what an alias stands for: for
  every type as written and for the type of every valid operand.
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

`go/types` of Go 1.27 does not answer three kinds of package in this
slice:

- It never ends on a used type whose ring of names goes through
  parentheses (`type A (B); type B A; var x A`). The recorder does
  not ask Go (`namesRing`) and records `endless`.
- It dereferences nil in `isInterfacePtr` and `Alias.Underlying` for
  a conversion to a pointer to an alias that is still being declared
  (`type T = A; type A = [nil + (*T)(a)]V`).
- An assertion in `recordTypeAndValue` fails for a constant without a
  value (after `constant shift overflow`) that goes to a defined type
  with the invalid type under it (`var d U = 017 << 1074; type U A`).

The checker here goes on and answers, and says `stuck` in `Checked`
where Go panics: `gotypes` notes a question that Go's checker has no
answer for, and `update_expr_type` notes Go's assertion. On every
recorded package `stuck` is true exactly where Go panicked.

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

## Deep nesting

The checker calls itself for each level of an expression and for each
constant that the one before refers to. `nested` in `deep.rs` counts
the levels: the first 128 run on the caller's stack and then a new
thread with 8 MiB of stack takes over every 2,000 levels. At 250,128
levels, or when the system gives no thread, the package is declined
with `Unchecked::Deep`. The parser stops at 100,000 levels of one
expression, so only a chain of constants gets that deep.

A level takes 480 to 1,280 bytes of stack with optimisation and up to
1,960 without. The steps that lead to themselves and so go through
`nested` are `raw_expr`, `type_expr` and each operand of
`update_expr_type`.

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

## Go versions

`Config::go_version` is the version of the package and a `//go:build`
line can ask for another one for its file (`version.rs`, with Go's
rule that a line which asks for less than go1.21 gets go1.21). `Lang`
says what a
file allows, and the checks so far are the number literals of go1.13
and the predeclared `any` and `comparable` of go1.18. A version newer
than go1.27 is an error, as in Go.

## Differences from Go

- A package outside the slice is declined instead of checked.
- A package on which Go panics or never ends gets an answer, with
  `Checked::stuck` for the first.
- A struct type with a tag that is no UTF-8 is declined: the names
  of the store are texts. Go keeps the bytes.
- Nesting past 250,128 levels is declined, where Go goes on until its
  stack of one gigabyte is full.
- Go's `mayConvert` ends with a test that neither operand is a
  pointer. Only nil and pairs of typed operands reach it, and both
  have their answer before, so it is not written.
- A long chain of string concatenations is checked in linear time. Go
  takes quadratic time: 1.3 seconds for 10,000 pieces.

## Left out until something can reach it

These parts of the Go functions above cannot be reached with what is
built. They are not written, because nothing could prove them: each
was a deliberate break that no recorded package noticed.

- `validVarType`: the words for an interface with type constraints
  other than `comparable`.
- `typInternal`: the error for an operator, a literal or a call where
  a type is written. The parser puts none there, and such a tree is
  declined.
- `operandString`: the words for a generic type.
- `op`: the error for an operator that Go's tables do not have, which
  the parser does not make.
- `error_.report`: the subscripts of type parameters that Go strips.
- `assignment`: the error for an operand that is no value, which
  `expr` refuses before, and the target without a type, which is the
  blank name of an assignment statement.
- `initVar`: making the operand invalid after `use of untyped nil`.
  Only the two variables of a value received with `, ok` read the
  operand afterwards, and that value is never nil.
- `arityMatch`: `missing type or init expr`. The parser gives a
  variable without a value a type, a bad one if none is written.
- `initVars`: a value for each variable and a call with several
  results. Package variables with a value each are checked one by one
  (`initVar`).
- `validType`: unions, the embedded types of interfaces, and the
  instances of generic types with their second list.
- `structType` and `embeddedFieldIdent`: `embedded field type has no
  name`. The parser gives an embedded field an identifier or a
  pointer to one, and the blank name where neither is written. Such
  a tree is declined.
- `structType`: `embedded field type cannot be unsafe.Pointer`. No
  import is built.
- `tag`: a tag that is no string. The parser reads only a string
  there.
- `collectParams`: `can only use ... with final parameter in list`,
  the anonymous parameter of a list with names, and `list contains
  both named and anonymous parameters`. The parser puts a bad
  expression where `...` is misplaced and gives every parameter of a
  mixed list a name. Such a tree is declined.
- `funcType`: receivers and type parameters.
- `cycleError`: `invalid cycle in declaration: a refers to itself`,
  for one constant or variable alone. `validCycle` leaves those to
  the order of the values.
- `objDecl`: the test that a constant or a variable reached again
  has no type. `ident` asks only for one without a type.
- `typeDecl`: type parameters, and the rule that a type parameter
  cannot be the right-hand side.

`composite_kind` in `operand.rs` and `object_kind` in `ident.rs` keep
Go's whole tables, though not every kind occurs.

## Go facts that the code keeps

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

## Not here yet

Local variables, interface types, selectors and composite literals,
type parameters, functions and statements, calls of functions and
built-in functions, imports, and with them most of Go's `Info`:
selections, instances, and the implicits other than parameters.
