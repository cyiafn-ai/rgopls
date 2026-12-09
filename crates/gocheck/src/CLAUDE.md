# crates/gocheck/src

The files follow Go's `go/types` at Go 1.27, and each names the Go
functions it is. Everything outside `checker.rs` is a function that
takes the `Checker`, because a type has one `impl` block here.

- `lib.rs` declares the modules and names what the crate offers.
- `checker.rs` is `check`, `Config`, `Checked` and the `Checker` with
  its `Env`, `Decl`, `Declares`, `Group` and `Delayed`: Go's
  `Checker`, `checkFiles` and `initFiles`.
- `built.rs` is `Unchecked`, why a package gets no answer, `built`,
  the rule on the syntax that decides it, and `Built`, an expression
  by its kind as far as the kind is checked.
- `source.rs` is `Source`, a file as the checker takes it, and
  `Files`, the positions of all files in one range and their text
  with `//line` comments applied.
- `version.rs` is `Lang` and `Since`, what a Go version allows, the
  version a `//go:build` line asks for and the version a file gets.
- `resolve.rs` declares the constants and the variables of the
  package scope: Go's `collectObjects`, `arityMatch` and
  `declarePkgObj`.
- `decl.rs` checks a declaration, also from the middle of another:
  Go's `packageObjects`, `objDecl`, `constDecl`, `varDecl` and
  `processDelayed`.
- `initorder.rs` is `InitOrder`, the order in which the variables get
  their values, and reports values that refer to themselves: Go's
  `initOrder`, `findPath` and `reportCycle`.
- `expr.rs` is `raw_expr`, `expr`, `expr_or_type`, literals and `*x`.
- `ident.rs` is a name as an operand or as a type, and a type as
  written: Go's `ident`, `typ`, `varType` and `typInternal`.
- `unary.rs` and `binary.rs` are the operators, `comparison.rs` the
  comparisons and `shift.rs` the shifts.
- `call.rs` is a call: a conversion, or the error for what is no
  function. `conversion.rs` is Go's `conversion` and `convertibleTo`.
- `constant.rs` is whether a constant fits a type, its rounded value
  and the overflow of an operation: Go's `const.go`.
- `untyped.rs` gives untyped operands their types: Go's
  `updateExprType`, `implicitTypeAndValue` and `convertUntyped`.
- `assign.rs` is Go's `assignableTo`, `assignment`, `initConst`,
  `initVar` and `initVars`.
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
(Go's `Info.Types`), `def`, `use_of`, `scope` and `version`. It reads
the tree of its file, which the caller keeps. A constant has its value
in the store (`Objects::value`). `Checked::init_order` is Go's
`Info.InitOrder`: each step is an `Initializer`, the variables that
get a value, the file of the value and the value as written.

## What is checked so far

`built` allows files whose declarations are `const` and `var`
declarations and whose expressions are names, literals, parentheses,
operators with one or two operands, `*x` and calls. A call must convert: a call of a
built-in function is declined while it is checked. Anything else is
`Unchecked`, so no answer is ever half right. The recorder applies the
same rule (`tools/gofixtures/built.go`), and a record is Go's whole
answer or the word `unbuilt`.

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
the constant (`Env::errpos`).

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
- Nesting past 250,128 levels is declined, where Go goes on until its
  stack of one gigabyte is full.
- Go's `mayConvert` ends with a test that neither operand is a
  pointer. Only nil and pairs of typed operands reach it, and both
  have their answer before, so it is not written.
- A long chain of string concatenations is checked in linear time. Go
  takes quadratic time: 1.3 seconds for 10,000 pieces.

## Left out until a type can be declared

These parts of the Go functions above can only be reached with a
declared type, a type parameter or a variable. They are not written,
because nothing could prove them: each was a deliberate break that no
recorded package noticed.

- `assignableTo`: the rule for types that differ and have one
  underlying type, and the test for an invalid operand or type.
- `convertibleTo`: types with identical underlying types that are not
  identical, and pointers to such types.
- `comparison`: types that cannot be compared (every pointer, basic
  type and predeclared interface can).
- `validVarType`: the words for an interface with type constraints
  other than `comparable`.
- `typInternal`: the error for an operator, a literal or a call where
  a type is written. The parser puts none there, and such a tree is
  declined.
- `operandString`: the words for a generic type and for a valid
  operand with an invalid type.
- `op`: the error for an operator that Go's tables do not have, which
  the parser does not make.
- `error_.report`: the subscripts of type parameters that Go strips.
- `recordTypeAndValue` over an entry that is still untyped.
- `objDecl`: the colours. A constant or a variable with a type is
  done, one that is entered and has none is on the path, and nothing
  else is asked.
- `assignment`: the error for an operand that is no value, which
  `expr` refuses before, and the target without a type, which is the
  blank name of an assignment statement.
- `initVar`: making the operand invalid where the check fails.
  Nothing reads the operand after a variable declaration.
- `arityMatch`: `missing type or init expr`. The parser gives a
  variable without a value a type, a bad one if none is written.
- `initVars`: a value for each variable and a call with several
  results. Package variables with a value each are checked one by one
  (`initVar`).

`composite_kind` in `operand.rs` and `object_kind` in `ident.rs` keep
Go's whole tables, though only pointers, interfaces, constants,
built-in functions and nil occur.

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

## Not here yet

Local variables, type declarations and type expressions beyond pointers,
functions and statements, calls of functions and built-in functions,
imports, and with them most of Go's `Info`: selections, implicits and
instances.
