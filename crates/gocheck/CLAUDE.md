# crates/gocheck

The type checker of Go packages: a port of the checker of Go's
`go/types`, at Go 1.27, on the types of `gotypes`. gopls gets nearly
everything it shows from the checker: diagnostics, hover, completion,
references. So the answer for a package is held to Go's own answer:
every error with its code and place, and what every expression and
identifier is.

The checker is built in slices. So far it checks packages of
constant, variable and type declarations (types made of names,
pointers, arrays, slices, maps, channels, structs, functions and
interfaces, also generic ones with type parameters and their
constraints, and instances of generic defined types and of
generic aliases), with
selectors of fields and
methods, composite literals, index and slice expressions, type
assertions and calls of functions, methods and the built-in
functions in their values, functions with and without type
parameters and methods without, with every statement in their
bodies and in those of function literals, also on values whose type
is a type parameter, and imports of packages that were checked into
the same store and of package `unsafe`, and methods of generic
types and methods with type parameters of their own. It declines
every other package, one that imports `C`, so
that it never gives half an answer. The server checks the packages
of a folder with it.

- `Cargo.toml` inherits everything from the workspace. `gotypes` is
  the types, `goconstant` the values, `gosyntax` the tree,
  `buildconstraint` and `gover` the Go version of a file, `gopath`
  the file names of `//line` comments and `gounicode` the text of
  bytes that are no UTF-8. `recorded` is for the tests and
  `stopwatch` for the benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records what `go/types`
  answers for packages it makes up: `main.go` writes the records,
  `survive.go` runs it again as a process of its own, which Go's
  checker can end or never leave, `check.go` runs the checker and
  writes its answer, `built.go` is
  the rule of what the Rust checker checks and of the packages Go is
  not asked about, `written.go` has the packages written by hand,
  `typed.go` those with type declarations, `shaped.go` those with
  struct and function types, `faced.go` those with interface
  types, `selected.go` those with selectors, `composed.go` those
  with composite literals, `indexed.go` those with index and slice
  expressions, `asserted.go` those with type assertions, `called.go`
  those with calls of built-in functions, `methods.go` those with
  functions and methods, `invoked.go` those that call functions
  and `append`, `stated.go` those with bodies of statements and
  `closures.go` those with function literals, `locals.go` those with
  local types, `flows.go` those with control flow, `labeled.go` those
  with labels, `switched.go` those with type switches and `select`, `ranged.go`
  those with `range`, `imported.go` those that import other packages
  and the packages they import, `unsafed.go` those that import
  package `unsafe`, `parametrized.go` those with generic types,
  `instanced.go` those with instances of generic types,
  `aliased.go` those with instances of generic aliases,
  `genericfuncs.go` those with generic functions, and what the
  random ones draw their generic functions from,
  `genericcalls.go` those that call and name generic functions,
  `genericrecvs.go` those with receivers with type arguments,
  `genericmethods.go` those with methods with type parameters of
  their own,
  `random.go` makes
  random ones and edits them, `shapes.go` writes their struct and
  function types, `faces.go` their interface types,
  `selectors.go` their selectors and the declarations that selectors
  find something in and `composing.go` their composite literals and
  the declarations whose types those literals are of, `indexing.go`
  their index and slice expressions and types with type arguments,
  `asserting.go` their type assertions, `calling.go` their calls of
  built-in functions, `declaring.go` their functions and methods,
  `stating.go` the statements of their bodies, `importing.go` their
  imports, their uses of imported packages and of package `unsafe`
  and the packages that a random record brings along,
  `parameters.go` their type parameter lists, constraints and
  generic declarations, and
  `corpus.go` reads the constant
  declarations of Go's own source for them, and the variable and
  type declarations that are in the slice. It is its own Go module.
  Nothing in the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program, `imports.go` its cases of two packages
  and of package `unsafe`, with the importer of both, and
  `generics.go` its cases of generic types, of their instances and
  of instances of aliases, of generic functions and of their calls.
  It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 4,457 packages
without needing Go: 1,624 packages written by hand, each at two Go
versions (none and go1.12), and 9 at a version of their own
(`versionedPackages`: what shows only between go1.12 and the
newest version, such as `comparable` for a type that is comparable
only by the specification, at go1.18, go1.19 and go1.20, or the
versions that inferring type arguments and naming a generic
function without them need), in `src/tests/recorded.tsv` (the first 1,200 records),
`src/tests/recorded2.tsv` (the next 800),
`src/tests/recorded3.tsv` (the next 600) and
`src/tests/recorded4.tsv`, and 1,200 random ones in
`src/tests/random.tsv`, `src/tests/random2.tsv` and
`src/tests/random3.tsv`, 400 each, and the packages by hand at the
newest version with 400 random ones, checked without function
bodies (Go's `IgnoreFuncBodies`), in `src/tests/bodiless.tsv`,
`src/tests/bodiless2.tsv` and `src/tests/bodiless3.tsv`. They are
ten files because a file that a test includes may not pass a
million bytes. After a change, compare
on large recorded files too:

```sh
cd crates/gocheck/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go build -o /tmp/gocheck-rec .
/tmp/gocheck-rec -n 100000 > /tmp/gocheck.tsv
/tmp/gocheck-rec -n 300000 -seed 2 > /tmp/gocheck2.tsv
GOCHECK_FIXTURES=/tmp/gocheck.tsv cargo test --release -p gocheck --lib a_recorded_file
```

Go takes 46 seconds for 100,000 packages and the comparison 10, and
the 17 records by hand on which Go never ends cost five seconds
each. Three
random packages of four declare variables too, two of three of those
declare types, two of three of those write struct and function
types, and two of three of those write interface types. Two of
three of those select: they write selectors where a value or a type
stands, and two times in three a file of theirs declares struct and
interface types with a few names and variables of them, so that a
selector finds something. Two of three selecting packages compose
too: one expression in six is a composite literal, and two times in
three a file of theirs declares struct, array, slice and map types
by name and variables whose values are literals of them, with keys
that are sometimes twice there, misspelled or of the wrong kind
(`composingDecls` in `composing.go`). Three of four selecting
packages index too: one leaf in seven is an operand that indexes or
slices, one expression in ten and one variable in three of a typed
file are indexed or sliced with constants, variables and what is no
index between the brackets, a composing file indexes its literals and
variables, and one type in thirty has type arguments (`indexing.go`).
Three of four selecting packages assert too: one leaf in eight is an
operand with a type assertion, one expression in twelve and one
variable in three of a typed file are asserted to a type of a list
that holds types with and without the methods of the interfaces, and
a selecting file asserts its variables of struct and interface types
(`asserting.go`). Two packages of three, of any kind, call built-in
functions: one leaf in ten is a call that makes sense of what a
package may declare, one expression in ten and one variable in four
of a typed file call a built-in function, mostly with as many
arguments as it wants, some of them types, `...` or names that are
no built-in function (`calling.go`). In a package that also declares
functions, half of those calls call a function, a method value or
expression or a value of a function type instead, with up to four
arguments, and a file adds now and then some of a list of functions
of every shape for them to find (`callingDecls`). Half of the
functions that a file declares have a body of up to five random
statements that go straight on, blocks up to two deep, with names a
body may declare or assign and values that make sense of them
(`stating.go`), and a large run adds functions of the Go tree whose
bodies are in the slice. A statement now and then makes, calls, runs
with `go` or `defer` a function literal up to two levels deep, and a
file now and then declares a variable whose value is one
(`funcLit`). A statement is now and then a declaration of one or two
local types, the type declarations of a file, an `if`, a `switch`, a
`for`, a branch with or without a label, a statement with a label, a
type switch, a `select` or a `range` over what a range goes over
and what it cannot, with variables declared, assigned or none
(`typeSwitch`, `selectStmt` and `rangeStmt` in `stating.go`).
One random package in three imports: its record brings up to four
packages along (one written by hand under the path `q`, now and then
one with errors or one that imports the next, `r`, a second package
named `q` under `x/q`, and one of random files under `dep`, in a
random order, each now and then with a token changed), a file starts
with one to three import declarations of those paths, of paths that
no package has and of what is no path, with names, dots and blanks,
one leaf in six and one type in eight is a qualified name, a name
that a dot import may bring or the name of a package alone, and a
file holds some of a list of declarations that use the packages as a
program does (`importing.go`). A record is the words of the files of
the package and, after a word `:path` for each, those of the
packages that the ones before it can import (`src/tests/CLAUDE.md`).
One random package in three that declares types has generic ones:
a type declaration has a list of one to three type parameters one
time in three (`declaring` in `parameters.go`), with constraints
that are `any`, `comparable`, a type, a union, `~` types, an
interface with or without elements, another type parameter, a
constraint of another package or what is no constraint; the names
of the type parameters in scope are leaves of the types; a file
adds some of a list of generic declarations (`genericDecls`), a
package that a record brings has constraints and generic types
(`depGeneric`), half of them in a file with a build line, and one
leaf in sixty is a literal with a subscript digit. In such a
package each of the names `T`, `U`, `V`, `A` and `B` has, one time
in two, a number of type parameters that its declarations mostly
take (`arity` in `random.go`), and a type with type arguments names
one of them five times in six with that many arguments, which are
types of every kind, type parameters in scope and other instances
(`instance` in `indexing.go`): so most instances are of a generic
type with the right count, and some are of what is not generic,
with too few or too many arguments, or of a generic alias.
One function in five that a random file declares has type
parameters, and one in two in a package with generic types
(`genericFunc` in `genericfuncs.go`): one to three type parameters
with constraints of a list that has every kind of type set (one
type, a union with and without `~`, with and without a common
underlying type, methods, `comparable`, an empty set, another type
parameter), parameters of types made of them, and a body of up to
six statements, most of them from lists of values and statements
that do to a value of type-parameter type what each rule is about
(`boundValues`, `boundStmts`), the rest random statements with the
type parameters among their types. A random call now and then names
such a function, and is checked as any call is. In a package with
generic types one function in four is a method whose receiver has
type arguments (`recvArgs` in `declaring.go`, `genericMethod`): on
the package's generic types with one to three type parameters,
blank ones, and what is no name or no generic type, with a
signature and a body like those of a generic function.
A large run draws on the
declarations of the Go tree at `runtime.GOROOT()`. After changing the recorder, record the gate's
files again:

```sh
/tmp/gocheck-rec -gate hand > /tmp/hand.tsv
head -1200 /tmp/hand.tsv > ../../src/tests/recorded.tsv
sed -n 1201,2000p /tmp/hand.tsv > ../../src/tests/recorded2.tsv
sed -n 2001,2600p /tmp/hand.tsv > ../../src/tests/recorded3.tsv
tail -n +2601 /tmp/hand.tsv > ../../src/tests/recorded4.tsv
/tmp/gocheck-rec -gate random > /tmp/random.tsv
head -400 /tmp/random.tsv > ../../src/tests/random.tsv
sed -n 401,800p /tmp/random.tsv > ../../src/tests/random2.tsv
tail -n +801 /tmp/random.tsv > ../../src/tests/random3.tsv
/tmp/gocheck-rec -gate bodiless > /tmp/bodiless.tsv
split -n l/3 -d /tmp/bodiless.tsv /tmp/bl.
mv /tmp/bl.00 ../../src/tests/bodiless.tsv
mv /tmp/bl.01 ../../src/tests/bodiless2.tsv
mv /tmp/bl.02 ../../src/tests/bodiless3.tsv
```

`-nobodies` records any run without function bodies: the word
`nobodies` after the version says so in each record.

`RECORDED_SHORTEST=/tmp/short.tsv` on the comparison writes the
shortest record that differs. `-run "check v= <words>"` prints Go's
whole answer for it, and the test `one_package_in_full` the Rust one
(`src/tests/CLAUDE.md`). `-show N` prints the package of the number
N of a run without asking Go.

Last on 2026-12-13, with methods with type parameters of their own
in the slice, all 1,316,425 answers of the two commands above and of
three more files of 300,000 (`-seed 3` to `5`) agreed against the
finished checker from the first run. Go answered 1,265,197 of the
packages in full. 43,911 are `unbuilt` on both sides (an import of
`C`, or a package on the way that is not built), where 67,062 were
before. 2,704 are `endless`, 4,156 are `panic`, 149 are `overflow`
and 308 may be one of two.

Before that, with receivers with type arguments in the
slice, all 1,316,235 answers of the two commands above and of three
more files of 300,000 (`-seed 3` to `5`) agreed against the finished
checker. Go answered 1,242,063 of the packages in full. 67,062 are
`unbuilt` on both sides (an import of `C`, a method with type
parameters, or a package on the way that is not built), where 89,288
were before: a receiver with type arguments is checked now. 2,713
are `endless`, 3,942 are `panic`, 146 are `overflow` and 309 may be
one of two. The first runs of seeds 3 to 5 found five faults older
than the slice, in packages it no longer declines: an instance hash
that went on after a type inside itself (Go stops at the first) and
type sets computed inside each other without end both overflowed
the stack, a variable in a cycle is named by the instance that is
its type, two embedded interfaces of an instance that bring one
method are no error before go1.14 (the instance's elements have no
place in Go), and an unknown constant that becomes an
`unsafe.Pointer` is a panic of Go. Each has a package by hand at the
end of `genericrecvs.go`.

Before that, with calls of generic functions in the slice,
all 1,315,905 answers of the two commands above and of three more
files of 300,000 (`-seed 3` to `5`) agreed against the finished
checker. Go answered 1,219,814 of the packages in full. 89,288 are
`unbuilt` on both sides (an import of `C`, a receiver with type
arguments, a method with type parameters, or a package on the way
that is not built), where 99,637 were before: a name of a generic
function is checked now. 2,663 are `endless`, 3,706 are `panic`,
142 are `overflow` and 292 may be one of two. The 32 packages by
hand in `genericcalls.go`, some written for survivors of the break
round below, and their versions of their own in `instanced.go`
agree too.

Before that, with generic functions in the slice, all
1,315,455 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed in the end, in one more run of
the five files against the finished checker. Go answered 1,209,020
of the packages in full, and about 247,000 of those declare a
generic function. 99,637 are `unbuilt` on both sides (an import of
`C`, a name that stands for a generic function outside its
declaration, a receiver with type arguments, a method with type
parameters, or a package on the way that is not built), where
66,487 were before: random calls and types now name generic
functions. 2,663 are `endless`, 2,488 are `panic`, 165 are `silent`,
132 are `overflow`, and 1,350 are one of those three that may be
`unbuilt`: a record of a package that declares a generic function
allows `unbuilt` beside them again (`mayDecline`), because the
checker declines where it meets the name of one, which Go may not
have reached. 66 packages by hand (`genericfuncs.go`) and a sample
of 20,000 random ones agreed before the large files were recorded;
those found three mistakes, each a package by hand now:

- A generic function named where a type is wanted (`var x []T`
  beside `func T[P any]()`) was checked, where the recorder calls
  every name of a generic function unbuilt: Go does not read the
  declaration there, so the checker looks at the type parameter
  list as written, and counts its names, since `func T [...]T` has
  a list that declares none.
- The question whether a constant string converts to a slice of
  bytes in a type set was asked outside `settled`, and with a type
  parameter for the element (`[P ~[]int, int *int]`) the package was
  declined for a stray need.
- A comparison of a value that is no type parameter with one that
  is (`x < y` with `x []P` and `y R`) was reported at the first
  operand: without another cause Go blames the second, also for the
  place.

Later on 2026-12-13, with instances of generic aliases in the
slice, all 1,314,735 answers of the two commands above and of three
more files of 300,000 (`-seed 3` to `5`) agreed from the first run
on. Go answered 1,241,244 of the packages in full, 320,812 of those
declare a generic type. 66,487 are `unbuilt` on both sides (an
import of `C`, a function or a receiver with type parameters, or a
package on the way that is not built), where 74,380 were before:
the rest gave a generic alias its type arguments. 2,727 are
`endless`, 3,842 are `panic`, 200 are `silent`, 138 are `overflow`,
and 97 are one of those three that may be `unbuilt`. Before this
slice a record of a package with a generic type and an index
expression allowed `unbuilt` beside a `panic`, an `overflow` or a
`silent`, 3,522 records in all: now only a struct tag that is no
UTF-8 does (`mayDecline`), so the checker is held to Go's panic on
every other of them. The files found nothing that 57 packages by
hand (`aliased.go`) had not: `gotypes` made instances of aliases
before, proven by its own files, and the checker only had to count
the type arguments where Go does.

On 2026-12-13, with instances of generic defined types in the
slice, all 1,313,810 answers of the two commands above and of three
more files of 300,000 (`-seed 3` to `5`) agreed in the end, in one
more run of the five files against the finished checker. Go answered
1,232,490 of the packages in full, 312,080 of those declare a
generic type and 37,736 hold an instance. 74,380 are `unbuilt` on
both sides (an import of `C`, a generic alias that is given type
arguments, a function or a receiver with type parameters, or a
package on the way that is not built), 2,707 are `endless`, 550 are
`panic`, 31 are `silent`, 130 are `overflow`, and 3,363 are a
`panic`, 150 a `silent` and 9 an `overflow` that may be `unbuilt`.
The files found nine mistakes that 85 packages by hand and the
gate's random ones had not, each a package by hand now
(`instanced.go`, `parametrized.go`):

- A receiver behind two pointers to an alias of an instance
  (`func (**A) m()` with `type A = T[int]`) was no error: Go's
  `unpointer` takes every pointer off before it follows the alias.
- The checker's stack overflowed on `type T[P any] T[map[uint8]P]`
  that is asked for what is under it before its declaration is
  read, where Go's `resolveUnderlying` goes from instance to larger
  instance without end. The same with two generic types that stand
  for instances of each other ran for minutes. `resolved` of
  `gotypes` now stops at the second instance of one generic type
  with the same right-hand side.
- The type set of a constraint with `comparable` beside a struct
  with a field of the constrained type parameter was asked for
  inside its own computation, without end: Go has a placeholder
  there. Latent since the slice before.
- Go waits for its own lock where an instance that the checker has
  let go is unpacked and a new interface asks for what is under
  that same instance. The recorder died on it (`survive.go` now
  knows Go's `all goroutines are asleep`), and the checker here
  went on.
- A package on which Go hangs early was declined as too deep,
  because the checker here went on to a ring that overflows Go's
  stack: once the types are stuck, a decline as too deep is
  dropped.
- A method of a generic type that an instance is asked for before
  the declaration of the method is read had the invalid type of the
  written receiver: Go's `expandMethod` reads the declaration
  first, and the method of the instance has the instance for a
  receiver (`src/CLAUDE.md`, "Instances").
- A method that an instance cannot make, because it is asked for
  while its own signature is read, was answered with the method of
  the generic type: Go panics.
- Two embedded instances that both have a method had the
  declarations of the two methods read in the wrong order: a
  question kept the last thing it needed, and keeps the first now.
- An instance that the checker has let go and that makes a larger
  instance of its generic type inside its own expansion was
  declined as too deep: Go goes on for longer than the recorder
  waits. Expansions that each made the next are stuck now, and ones
  that go into type arguments are too deep as before.

A tenth mistake no file found, only a package written for the break
round: an alias of an instance whose generic type holds itself
behind a ring of another type (`type V = G[int]`) got no
`invalid recursive type`, because `valid_type` looked at the written
right-hand side before it followed the alias.

Later on 2026-12-12, with declarations of generic types in the
slice, all 1,312,690 answers of the two commands above and of three
more files of 300,000 (`-seed 3` to `5`) agreed in the end, in one
more run of the five files against the finished checker. Go answered
1,261,087 of the packages in full, and 315,332 of those declare a
generic type. 47,804 are `unbuilt` on both sides (an import of `C`,
a generic type that is given type arguments, a function with type
parameters, or a package on the way that is not built), 2,888 are
`endless`, 627 are `panic`, 31 are `silent`, 47 are `overflow`, and
203 are a `panic` and 3 an `overflow` that may be `unbuilt`. The
files found five mistakes that the packages by hand and the gate's
random ones had not, each a package by hand now (`parametrized.go`,
`unsafed.go`):

- A generic alias that is given the wrong number of type arguments
  was reported and the check went on. Go has by then computed the
  type sets of the interfaces in the alias (it writes them for the
  hash of the instance), which a struct that holds itself and is
  embedded there shows. Both sides decline now (`src/CLAUDE.md`,
  "Type parameters").
- A generic type among arguments that are only marked used, because
  the call is wrong already, was reported as used without
  instantiation. Go's `use` allows a generic operand.
- The size of a struct type that holds itself, asked where the
  struct is still under the type, overflowed the stack of the
  checker, as it does Go's: the test run died. The checker of
  package `unsafe` had this before; `is_endless` of `gotypes` ends
  it (`src/CLAUDE.md`, "Package unsafe").
- An interface with `comparable` beside a struct with a field of a
  type parameter's type was declined when the constraint of the type
  parameter is no interface: the type set asked what is under the
  type parameter outside `settled`.
- `[P interface{}, Q interface{}]` was written `[P, Q interface{}]`:
  both constraints were the one empty interface of the universe.

On 2026-12-12, with package `unsafe` in the slice, all 1,312,020
answers of the two commands above and of three more files of 300,000
(`-seed 3` to `5`) agreed from the first run on. Go answered
1,231,169 of the packages in full, and 356,664 of those name package
`unsafe`. 76,818 are `unbuilt` on both sides (an import of `C`, a
type parameter, or a package on the way that is not built), 3,209 are
`endless`, 736 are `panic`, 30 are `silent`, 47 are `overflow` and 11
are a `panic` that may be `unbuilt`. The random packages import
`unsafe` in one file of three or more, call its functions with
arguments of every kind, and one record in seven brings a package
whose types have sizes that wait for themselves (`depSized` in
`importing.go`).

Earlier on 2026-12-12, with imports in the slice, all 1,311,874 answers of
the two commands above and of three more files of 300,000 (`-seed 3`
to `5`) agreed in the end, in one more run of the five files against
the finished checker. Go answered 1,199,125 of the packages in
full, and 312,316 of those have an import declaration. 108,810 are
`unbuilt` on both sides (an import of `unsafe` or `C`, or a package
on the way that is not built), 3,129 are `endless`, 731 are `panic`,
32 are `silent` and 47 are `overflow`. The files found two mistakes
that 43 packages by hand and the gate's random ones had not, each a
package by hand now (`imported.go`): a method named like a field
that another package does not export is no clash, because the two
names are of two packages (`same_id`), and `is_complete` walked the
names a type leads to for at most as many steps as the package has
declarations, so a package of one declaration with a literal of an
alias of another package was declined as too deep. A third record
differed by the recorder's own doing: it sorted every run of
`redeclared in this block` at one place, and two parameters of one
name in a value that a constant inherits are such a run. It sorts
only at the dot of a dot import now, and the fifth file was recorded
again.

Earlier on 2026-12-12, with `range` in the slice and with it every
statement, all 1,311,440 answers of the two commands above and of
three more files of 300,000 (`-seed 3` to `5`) agreed. Go answered
1,265,233 of the packages in full, and 261,194 of those have a
`range`. 42,251 are `unbuilt` on both sides, 3,133 are `endless`, 746
are `panic`, 30 are `silent` and 47 are `overflow`. The checker
agreed with every record from the first run on. One record showed a
gap in the recorder: Go's stack overflowed on a package with a struct
tag that is no UTF-8, which the checker declines when it reaches it,
and nobody knows whether Go would have. Such a record now allows both
answers, `overflow` and `unbuilt`, as one that Go panics on already
did (`mayDecline` in `built.go`, asked by `survive.go`).

Earlier on 2026-12-12, with type switches and `select` in the slice, all
1,311,120 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed. Go answered 1,264,020 of the
packages in full, and about 296,000 of those have a type switch or a
`select`. 43,159 are `unbuilt` on both sides, 3,178 are `endless`,
682 are `panic`, 33 are `silent` and 48 are `overflow`. The random
packages of the gate found one mistake, which had been on `main`
since labels: Go's `hasLabel` belongs to the body that is checked,
and the checker here kept it for the whole package. Only a statement
that is not checked shows it: a label in a clause of a `select` that
neither sends nor receives, in a body without another label, after
any body with one.

On 2026-12-11, with labels in the slice, all 1,310,850 answers of the
two commands above and of three more files of 300,000 (`-seed 3` to
`5`) agreed. Go answered 1,263,510 of the packages in full, and about
a fifth of those have a label or a `goto`. 43,322 are `unbuilt` on
both sides, 3,183 are `endless`, 753 are `panic`, 33 are `silent`
and 49 are `overflow`. They found no mistake.

On 2026-12-11, with control flow in the slice, all 1,310,670 answers
of the two commands above and of three more files of 300,000 (`-seed
3` to `5`) agreed. Go answered 1,261,927 of the packages in full, and
about 417,000 of those have an `if`, a `switch` or a `for`. 44,844
are `unbuilt` on both sides, 3,072 are `endless`, 742 are `panic`,
34 are `silent` and 51 are `overflow`. They found no mistake.

On 2026-12-11, with local types in the slice, all 1,310,500 answers
of the two commands above and of three more files of 300,000 (`-seed
3` to `5`) agreed. Go answered 1,264,822 of the packages in full, and
about 220,000 of those declare a type in a body. 41,729 are `unbuilt`
on both sides, 3,117 are `endless`, 756 are `panic`, 31 are `silent`
and 45 are `overflow`. They found no mistake.

On 2026-12-11, with function literals in the slice, 1,310,388 of the
1,310,390 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed. Go answered 1,274,166 of the
packages in full, and about 430,000 of those write a function
literal. 32,187 are `unbuilt` on both sides, 3,214 are `endless`, 764
are `panic`, 33 are `silent` and 26 are `overflow`. The two left are
packages of aliases and embedded structs in composite literals on
which Go ran for minutes (`silent`) and the checker here declines as
`overflow`, as main does. The files found three mistakes: the
overflow of a constant shift in a statement was reported at the
operator, where Go, with no expression of the operand, gives no
place; Go checks a method that it found with the wrong signature
again before it writes the cause, so a cycle through it is reported
twice; and Go's `isComplete` walks a ring of names that a broken file
leaves behind until its stack overflows, where the checker here
stopped and went on.

On 2026-12-11, with bodies of statements that go straight on in the
slice, all 1,310,290 answers of the two commands above and of three
more files of 300,000 (`-seed 3` to `5`) agreed. Go answered
1,272,473 of the packages in full, and about 554,000 of those have a
function with a body of statements. 33,961 are `unbuilt` on both
sides, 3,121 are `endless`, 682 are `panic`, 31 are `silent` and 22
are `overflow`. The second file found two mistakes: Go asks what is
under the type of an indexed value before anything else, and panics
where a declared type has no underlying type yet; and the calls of
`panic` that end a body were first noted by their place in the tree
alone, which another file has too. The break round then found that
no package by hand had an assignment that fails in a body, an
operator that overflows a constant through `++`, or a variable left
unused by an assignment that fails.

On 2026-12-11, with calls of functions and of `append` in the slice,
1,310,139 of the 1,310,140 answers of the two commands above and of
three more files of 300,000 (`-seed 3` to `5`) agreed. Go answered
1,273,147 of the packages in full, and about 625,000 of those call a
name that may be a function, a method or `append`. 33,043 are
`unbuilt` on both sides, 3,127 are `endless`, 770 are `panic`, 31 are
`silent` and 22 are `overflow`. The one left is a package of aliases
and embedded structs in composite literals on which Go ran for
minutes without an answer (`silent`) and the checker here declines
as `overflow`, as main does. The first file found two mistakes, each
in what the count error of a call writes of an invalid argument: Go's
`selector` makes the type of an operand that fails the invalid type,
and the element of a variadic parameter is written as a type, not as
a summary. The second found that an index expression of a type keeps
the type that it is read as.

On 2026-12-11, with function and method declarations in the slice,
1,312,881 of the 1,312,882 answers of the two commands above and of
three more files of 300,000 (`-seed 3` to `5`) agreed. Go answered
1,255,232 of the packages in full, and 517,385 of those declare a
function. 53,750 are `unbuilt` on both sides, 3,090 are `endless`,
747 are `panic`, 132 of them with `unbuilt` as a second answer, 37
are `silent` and 26 are `overflow`. The one left is Go's assertion
that a defined type has a right-hand side, met where a composite
literal in the length of an array in the type's own declaration is
assigned to it through aliases that hold each other: Go panics, and
the checker here goes on to `valid_type`, which goes down without end
through the aliases and declines the package as `overflow`. Main
answers the same. The files found eight mistakes, each a package by
hand now (`methods.go`): `...` in a receiver, the methods of a type
that a direct cycle made invalid, a receiver with type arguments,
the type of a type name that a cycle made invalid after it was read,
methods that `missingMethod` declares, the type sets it computes only
where `implements` has not answered, methods of a defined pointer
type that its lookup finds, and two types embedded at one depth that
were compared before the walk went down to them (a mistake of
`gotypes` that main has too).

On 2026-12-11, with calls of built-in functions in the slice, all
1,309,420 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed. Go answered 1,256,660 of the
packages in full, and 399,430 of those call a built-in function.
48,834 are `unbuilt` on both sides, 3,155 are `endless`, 715 are
`panic`, 109 of them with `unbuilt` as a second answer, 31 are
`silent` and 25 are `overflow`. The first file found one mistake that
the packages by hand had missed: whether an expression has called a
function belongs to the declaration that is checked, as Go's
`environment` holds it, so a call in the value of a variable that the
argument of `len` refers to does not make the length a value.

Before that, with type assertions in the slice, all 1,309,150
answers of the two commands above and of three more files of 300,000
(`-seed 3` to `5`) agreed, and so did the gate's packages on the
first run. Go answered 1,266,489 of the packages in full, and 63,423
of those assert a type. 38,744 are `unbuilt` on both sides, 3,188 are
`endless`, 673 are `panic`, 95 of them with `unbuilt` as a second
answer, 32 are `silent` and 24 are `overflow`.

Before that, with index and slice expressions in the slice, all
1,308,910 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed. Go answered 1,266,088 of the
packages in full: about 80,100 of those index a value or a type and
about 52,400 slice one. 38,959 are `unbuilt` on both sides, 3,146 are
`endless`, 671 are `panic`, 32 are `silent` and 14 are `overflow`.

The large files found four mistakes that the packages by hand had
missed: a literal where a type is read lost its untyped record, `T[int]`
with `T` an alias of the invalid type must give `T` without an error,
an embedded field may be written `T[int]`, and any expression that is
no type where one is read is `is not a type`. They also found a hang
that was on `main`: once a package was declined
for its depth, `valid_type` went down aliases that hold each other
again from every level on its way up. Go overflows its stack there
(`overflow`); rgopls now declines in 0.06 s.

Before that, on 2026-12-09, with composite literals in the slice,
all 1,308,450 answers of the two commands above and of three more files of 300,000
(`-seed 3` to `5`) agreed. Go answered 1,256,836 of the packages in
full, and 194,376 of those write a composite literal. 47,723 are
`unbuilt` on both sides, 3,142 are `endless`, 704 are `panic`, 120
of them with `unbuilt` as a second answer, 31 are `silent` and 14
are `overflow` (see below).

With composite literals the large files found no mistake in the
checker, and the recorder two more places where Go 1.27 gives no
answer: the panic for a literal without a type inside a literal of a
type that is still being declared, and a lookup that never ends,
which stopped the recording of the fourth file for good until the
recorder learned to kill a silent process. The lookup of `gotypes`
never ended there either, also for a selector, so that fault had
been on `main` since selectors. Two lessons for the generator: a
random type needs a hard end of its depth, because a soft one
(`type T *T` at depth 0) overflowed Go's stack twice, and a
recording must send what Go writes to its error stream to a file,
since one such trace is 30,000 bytes. A tally of the errors that Go reports for 2,500 random packages
with a brace behind a type (`-run` for each, the words counted)
showed every error of a literal between 7 and 240 times but `is not
a field`, which only a package by hand has.

With selectors all 1,307,740 answers of
the two commands above and of three more files of 300,000 (`-seed 3`
to `5`) had agreed. Go answered 1,251,755 of the packages in full, and
42,658 of those answers hold a selection. 52,075 are `unbuilt` on
both sides, 3,230 are `endless`, 669 are `panic`, 162 of them with
`unbuilt` as a second answer, and 11 are `overflow` (see below). An
answer has what every selector expression selects since then.

With selectors the packages by hand found one mistake: a field of
`(&s)`, a value of a pointer type, was a value, where Go makes every
field that is found through a pointer a variable. The random
packages found none in the checker and two more places where Go 1.27
gives no answer: the panic of a lookup through an embedded type that
is still being declared, and a stack overflow, which ended the
recording of the fourth file after 5,984 random packages. They
had also shown what the recorder lacked. A random name is seldom a field
of a random type: 3 to 5 of 1,150 answers held a selection. Two files
of three in a selecting package now declare struct and interface
types over a few names and variables of them (`selectingDecls` in
`selectors.go`), and 40 of 1,148 answers of the gate hold one.

With interface types all 1,306,620 answers had agreed. An answer has
the type set of every interface type with an element since then,
because the set shows what no error does: which of two interfaces
inside each other was computed first. The first two packages by hand
had found one
mistake (`assignable_to` asked for the names of two types before it
compared them, so two interfaces inside each other were computed in
the other order), and the 1,200 random packages of the gate one: a
method kept the defined type for its receiver after a cycle through
its own parameters had made the name invalid. After that the five
large files agreed but for one package in 1.3 million, which was no
interface at all: two aliases, both still being read, compared with
each other (`src/CLAUDE.md`, "Interface types"). The deliberate
breaks then found three things that no package showed, each a
package by hand now (`faced.go`): what a type set found must be
reported before another check is put off, before the checker enters
a declaration in another file, and the Go version must be told again
when it comes back from one.

With struct and function types all 1,305,220 answers had agreed, and
the random runs had found no mistake
after the packages by hand passed. Those had found three: a tag on
the first field of a struct was lost, a parameter without a name
after `...` stood at the dots and not at its type, and only the first
part of an error of two parts was moved to the constant that inherits
the value. The deliberate breaks then found three things that no
package showed, each a package by hand now (`shaped.go`): a struct
that holds itself compared with itself, an interface in a struct that
is compared, and a field of a defined type or of a struct type before
the field that makes a struct hold itself. And the recorder did not show the place
from which a parameter is seen until a break by hand asked for it.

With types alone in the slice all 1,304,070 answers had agreed, and
the random runs had found more mistakes than those of the
two slices before together, after the packages by hand passed. Each
is a package by hand now (`typed.go`). Four were ordinary: `[]byte(s)`
refused because `byte` is its own basic type, a tuple missing as the
type of a value received with `, ok`, an alias of the invalid type
treated as a valid type, and the alias type of a variable made
invalid by the report of a cycle. The others were all one kind: a
type that Go asked about before it was found to be inside itself,
and that so stayed valid, or the other way round (`src/CLAUDE.md`,
"Where Go asks"). No reading of Go's
source found these places as fast as a Go built with a print in
`resolveUnderlying` and `unalias`:

```sh
cp -r "$(GOTOOLCHAIN=go1.27.0 go env GOROOT)" /tmp/goroot && chmod -R u+w /tmp/goroot
# add the print to src/go/types/named.go and alias.go, then
GOTOOLCHAIN=local GOROOT=/tmp/goroot /tmp/goroot/bin/go build -o /tmp/gocheck-rec-dbg .
```

An overlay does not work: the go command refuses one for files of
the module cache, where a downloaded toolchain lives.

### Where Go gives no answer

The recorder found seven bugs of `go/types` at Go 1.27
(`src/CLAUDE.md`, "Where Go does not come back"). It does not ask Go
about a package whose type declarations name each other in a ring
through parentheses (`namesRing` in `built.go`), because Go may never
end there, and writes `endless`. It catches a panic of the checker
and writes `panic`, and `panic`, `or` and `unbuilt` on three lines
for a package that also has what the Rust checker declines when it
reaches it (`mayDecline` in `built.go`: a struct tag that is no
UTF-8): nobody knows whether Go would
have reached that place.

Two bugs it cannot catch inside one process: Go's stack overflows,
and that ends a Go program whatever it defers, and a lookup of Go
never ends where no rule on the syntax says so. So the recorder
records in other processes of itself (`survive.go`). A process is
asked for the packages from one number on (`-from`), writes an empty
line when it has come to that package and each record when it has
it. When it dies of a stack overflow, the package after its last
record gets the answer `overflow`, and a new process goes on behind
it. When it writes nothing for five seconds (a minute before the
empty line), it is killed and the package gets `silent`, `or` and
`panic` on three lines: nobody waited for how Go would end, and the
Rust checker says `stuck` as for a panic. The time is the only
proof, so a `silent` record of a busy machine deserves a second
look. The Rust checker declines such a package for its depth
(`Unchecked::Deep`, after 0.06 seconds), and the test writes that as
`overflow`. Four random packages in 1.3 million overflow, and one
is silent.

With variables alone in the slice, all 400,956 answers of the two
commands had agreed, and the first run had found one mistake: the
code of a value that does not implement the interface it is assigned
to.

For constants alone, the first runs had found six
mistakes, all in what a message or a record shows and none in a value
or a type: the number in the error of a constant too large for its
type, the place named by `extra init expr at`, a string with bytes
that are no UTF-8 beside its value, a `//line` comment without a file
name, the unknown value of a constant in a cycle, and an error that
ends past the end of the file.

## Benchmark

```sh
cargo run --release -p gocheck --example bench > /tmp/rust.tsv
(cd crates/gocheck/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. Both programs
check parsed files and must print the same work: the errors plus the
names of the package.

Lowest medians of five runs each, taken in turn on 2026-12-10, in
nanoseconds for one check:

| case | Rust | Go 1.27 | Go / Rust |
| --- | ---: | ---: | ---: |
| `check/small` | 7,068 | 13,872 | 2.0 |
| `check/table` | 864,556 | 5,135,503 | 5.9 |
| `check/errors` | 635,559 | 3,386,580 | 5.3 |
| `check/joined` | 6,719,084 | 1,350,956,385 | 201 |
| `check/forward` | 3,272,110 | 11,648,571 | 3.6 |
| `check/files` | 3,962,836 | 20,529,553 | 5.2 |
| `check/vars` | 711,340 | 4,800,531 | 6.7 |
| `check/types` | 336,127 | 2,376,584 | 7.1 |
| `check/shapes` | 664,192 | 5,275,441 | 7.9 |
| `check/faces` | 1,046,703 | 7,558,568 | 7.2 |
| `check/selects` | 747,738 | 6,958,286 | 9.3 |
| `check/literals` | 1,981,784 | 10,419,927 | 5.3 |
| `check/indexes` | 758,947 | 6,381,962 | 8.4 |
| `check/asserts` | 762,954 | 5,300,194 | 6.9 |
| `check/builtins` | 795,570 | 7,292,144 | 9.2 |
| `check/funcs` | 570,220 | 5,464,384 | 9.6 |
| `check/calls` | 1,510,145 | 8,944,320 | 5.9 |
| `check/bodies` | 4,570,538 | 43,545,325 | 9.5 |
| `check/closures` | 2,692,670 | 16,733,552 | 6.2 |
| `check/locals` | 4,710,547 | 31,099,222 | 6.6 |
| `check/flow` | 4,378,476 | 43,684,722 | 10.0 |
| `check/labels` | 5,321,031 | 55,064,479 | 10.3 |
| `check/switches` | 8,360,382 | 59,896,790 | 7.2 |
| `check/ranges` | 9,341,388 | 83,862,413 | 9.0 |
| `check/imports` | 1,105,182 | 11,046,896 | 10.0 |
| `check/unsafes` | 894,002 | 7,890,271 | 8.8 |
| `check/generics` | 1,284,789 | 8,810,785 | 6.9 |
| `check/instances` | 1,624,959 | 11,838,918 | 7.3 |
| `check/aliases` | 1,379,072 | 10,377,516 | 7.5 |
| `check/tparams` | 4,849,402 | 26,555,087 | 5.5 |
| `check/gcalls` | 4,350,284 | 37,611,292 | 8.6 |
| `check/gmethods` | 2,562,192 | 30,982,349 | 12.1 |
| `check/mtparams` | 3,784,912 | 26,150,804 | 6.9 |

`check/asserts` was timed after the others, in five runs of its own
on 2026-12-10, and `check/builtins` in three runs on 2026-12-11, as
was `check/funcs`, and `check/calls` in three runs on a busier
machine on 2026-12-11 (`check/builtins` took 1.27 ms there), a file of
1,000 declarations of eight kinds: a variadic function of two results,
a function of two results, a struct type, a method of it, two pairs of
variables that share the results of a call, a variable that calls a
method with `append` in an argument, and a pair that calls the
variadic function with `...`. `check/funcs` is a file of 1,000
declarations: 125 struct types,
each with a method of a value and one of a pointer receiver, functions
without a body, and variables that hold method values, method
expressions and functions. `check/bodies`, five runs on 2026-12-11,
is a file of 1,000 functions with bodies of about twelve statements:
`:=`, `var`, `+=`, `++`, a map value with `, ok`, a call of the
function before and `return`. The checker answered it 9% faster once
the sets of used variables, of calls of `panic` and of the names of
a `:=` took the `Mix` hash of `gotypes` instead of the standard one.
`check/closures`, five runs on 2026-12-11, is a file of 1,500
declarations: pairs of variables whose values are function literals,
the second calling the first of the pair before, and functions whose
body makes two literals that read and write the function's named
result and calls them. `check/locals`, five runs on 2026-12-11, is a
file of 1,000 functions that each declare a struct type with a
pointer to itself, an alias of a slice of it, a defined type and an
interface, and make values of them. `check/flow`, five runs on
2026-12-11, is a file of 1,000 functions with a loop whose `if`
continues or breaks, and a switch whose case falls through to the
default. `check/labels`, five runs on 2026-12-11, is a file of 1,000
functions with two loops, the inner one continuing or breaking the
outer one by its label, and a `goto` forward. `check/switches`, five
runs on 2026-12-12 on a slower day (`check/labels` took 6.7 ms and
Go 51.0 ms), is a file of 1,000 functions with a type switch that
names its value and has five clauses, and a `select` that receives
twice, sends and has a default. `check/ranges`, five runs on
2026-12-12 (`check/switches` took 8.6 ms and Go 67.2 ms), is a file
of 1,000 functions that range over a slice, a map and the slices in
it, a string, a channel, an integer and a function, with variables
declared, and over the slice once more with a variable assigned.
`check/imports`, three runs on 2026-12-12 on a slower day
(`check/ranges` took 9.6 ms and Go 93.2 ms), is two packages checked
into one store: a package `q` of 125 groups of a constant, a struct
type, a method of it, a function and a variable, and a file of 1,000
declarations that imports it and uses its names: values with its
constants, variables and literals of its types, fields and methods
of them, functions over its types, calls of its functions, its
interface, and structs that embed its types. `check/unsafes`, three
runs on 2026-12-12 (`check/imports` took 1.08 ms and Go 11.3 ms),
is a file of 1,000 declarations that imports
`unsafe`: 125 struct types, a variable of each, constants of its
size, of the alignment of a field and of the offset of another, a
pointer to the variable, the pointer moved by `Add` and converted
back, a slice made of a pointer to a field, and the pointer as a
`uintptr`. `check/generics`, three runs on 2026-12-12
(`check/unsafes` took 0.93 ms and Go 6.7 ms), is a file of 1,000
declarations of eight kinds: a constraint interface of a union, a
generic struct type, a map type of two type parameters, a slice type
with that constraint, a function type, a struct type with a union
and an interface written in its list, a generic alias, and a generic
interface type that embeds the constraint. None is given type
arguments. `check/instances`, three runs on 2026-12-13
(`check/generics` took 1.21 ms and Go 8.42 ms), is a file of 1,000
declarations of eight kinds: a constraint interface, generic struct,
map and slice types, variables and composite literals of their
instances, struct types that embed and hold instances, and values
that select through them. `check/aliases`, three runs on 2026-12-13
while a recording ran (`check/instances` took 1.64 ms and Go
12.9 ms), is the same file with generic aliases of a struct, a map
and a slice type in place of the generic defined types.
`check/tparams`, three runs on 2026-12-13 while two recordings ran
(`check/aliases` took 1.43 ms and Go 9.0 ms), is a file of 1,000
generic functions of eight kinds, none of them called: arithmetic
with a converted constant, a comparison in a range over a slice, an
index of a type parameter with a slice under it, `make` and `append`
over the keys of a map, an index and a slice of a string or a slice
of bytes, a method through a pointer to a type parameter, a map
under a type parameter that is indexed and deleted from, and a
conversion between type parameters with `min`. `check/gcalls`,
one run on 2026-12-13 while a break round ran (`check/tparams` took
5.43 ms and Go 25.1 ms; an earlier run while a recording ran had
4.55 ms against 26.6 ms), is a file of 1,000 declarations in groups of
eight: two generic functions, a call that infers its type arguments,
one that gives them, a function value inferred from the type of its
variable, a generic function as an argument, a generic function that
calls one in its body, and a call with type arguments given in part.
`check/gmethods`, one run on 2026-12-13 while two recordings ran, is
a file of 1,000 declarations in groups of eight: a generic struct
type, a method of a value and one of a pointer receiver, a method
that calls both, a generic map type, a method with two receiver type
parameters, a variable that calls methods of instances, and a method
value of an instance.
`check/mtparams`, one run on 2026-12-13 while a recording ran, is a
file of 1,000 declarations in groups of eight: a generic struct type,
three methods with type parameters of their own, one of them of a
pointer receiver, a plain type with a generic method, and calls that
infer the methods' type arguments and that give them.

The machine was noisy: two medians of one case could be apart by
half, so a difference of a few in 100 between two tables says
nothing. With receivers with type arguments the instructions of the
29 cases before that check one package are -0.00% to +0.73% of those
of the checker before them (callgrind, 3 rounds each): +0.73% for
`check/closures`, +0.58% for `check/literals`, +0.54% for
`check/faces`, under +0.5% for the rest; a receiver is read by a
function of its own now (`collect_recv`), and a type set computed
inside others counts how deep it is.

With calls of generic functions the instructions of the
28 cases before that check one package are +0.48% to +3.14% of those
of the checker before them (callgrind, 3 rounds each): +3.1% for
`check/bodies` and `check/closures`, +2.8% for `check/calls` and
`check/tparams`, under +2.6% for the rest. What they pay is Go's own
work: every expression asks whether a function type it has is
generic, every value that goes to a declared type asks what is
under it and keeps an aim (`Aim`, `aim_at`) that only a generic
function turns into a target, and the end of `raw_expr` is no longer
one function with what it calls. A first count was +1% to +6%: each
target wrote its words (`Target::desc` was a `String`) and asked for
the function type under its type whether or not the value was a
generic function; `Desc` writes them for an error only, and
`new_target` is asked only by a generic function now.
Before that, with generic functions the instructions of the 27 cases
before that check one package are -5.66% to +2.06% of those of the
checker before them (callgrind, 3 rounds each): -5.66% for
`check/generics`, whose syntax walk no longer looks into array
lengths for a type parameter, -1.5% and -1.2% for `check/instances`
and `check/aliases`, +2.06% for `check/ranges`, +1.6% for
`check/literals`, +1.5% for `check/small`, and -0.2% to +1.3% for
the rest. No old case has a value of type-parameter type. What they
pay is the question whether a type is a type parameter where a
range, a literal, a call and an assignment used to ask at once what
is under a type, and `new_target` and the middle of `range_stmt` as
functions of their own. A first count was +2.76% for
`check/literals`: `common_under` walked a type set for every type,
and answers a type that is no type parameter with what is under it
now. With instances of generic aliases the instructions of the
26 cases before that check one package are -0.07% to +0.03% of
those of the checker before them (callgrind, 3 rounds each): an
older case reaches one new test, whether the generic type of an
instance is an alias. With instances of generic types the instructions of the 25
cases before that check one package are -1.75% to +1.29% of those of
the checker before them (callgrind, 3 rounds each): -1.75% for
`check/asserts`, -1.73% for `check/selects`, -1.66% for
`check/types`, +1.29% for `check/ranges`, +1.26% for
`check/builtins`, and between -0.6% and +0.9% for the rest. No old
case makes an instance. What they pay is that every question about
a type goes through `settled` of `gotypes` (`src/ask.rs`), which
asks once and looks whether an instance was needed; what they gain
is that the type under a declared type and a type set are answered
from what is kept before a `Compare` is made. A first version cost
up to +3.1% (`check/locals`): `late::under` was a call for every
declared type, and answers from the kept cell inline now. With
declarations of generic types the instructions of the
24 cases before that check one package are -0.38% to +4.43% of those
of the checker before them (callgrind, 3 rounds each): +4.43% for
`check/types`, +2.55% for `check/errors` and `check/locals`, +2.45%
for `check/shapes`, about +2% for `check/faces`, `check/selects` and
`check/asserts`, and +0.9% to +1.9% for the rest. No old case has a
type parameter. What they pay is asked of every package now: each
type declaration reports its version and puts off the question
whether its right-hand side is a constraint of another package, each
operand and each type that is read is asked whether it is generic,
the syntax walk looks at each type spec for a type parameter list,
and each message is searched for the bytes of a subscript digit. A
first version cost +1% to +9%: the syntax walk had become recursive
with a second call site, so that every node cost a call (one loop
over a list of walks now), the search of the messages decoded every
character (a search for one byte first now), and the generic
question was a call for every operand (inlined up to the test for a
declared type now). The rest was left: an inlining that flips moves
a case by half a percent either way.
With package `unsafe` the instructions of the 23 cases
before that check one package were -0.00% to +0.20% of those of the
checker before it (callgrind, 3 rounds each): no old case imports
`unsafe`. The most are +0.20% for `check/labels`, +0.11% for
`check/indexes` and +0.10% for `check/flow`. The one function of an
old case that changed is `is_valid_index`, which takes the rule of
its caller now and is a call where it was part of `index`; the rest
is taken to be where the compiler puts the code, which was not looked
into further.
With imports the instructions of the 23 cases before were
+0.18% to +0.66% of those of the checker before them, and -1.46% for
`check/joined` (callgrind, 3 rounds each): no old case imports
anything. What they pay is in `ident`, about eight instructions for a
name: the hint a selector leaves for its first name and the question
whether a dot import brought the name. A first version looked the
first name of every selector up twice, as Go does, once to see whether
it is a package and once as an operand, and cost `check/selects`
2.61% and `check/indexes` 2.37%. The selector now hands what it found
to `ident` (`Checker::looked_up`), and the text of a name is read only
where an error needs it. With `range` the instructions of the 22 cases before were
-0.01% to +0.15% of those of the checker before it (callgrind, 3
rounds each): no old case has a `range`. With type switches and `select` the instructions of the 21
cases before were -0.50% to +0.22% of those of the checker before
them (callgrind, 3 rounds each): no old case has either, and what
moves is where the compiler puts the code. With labels the instructions of the 20 cases before were
-0.04% to +0.12% of those of the checker before them (callgrind, 3
rounds each): no old case has a label. What a change costs the old cases is counted in
instructions (callgrind, a scratch crate for each side that runs one
case, minus a run of no rounds), against the checker before control
flow, in 3 rounds each:

| case | before | with control flow | |
| --- | ---: | ---: | ---: |
| `check/small` | 311,606 | 311,646 | +0.01% |
| `check/table` | 37,900,909 | 37,867,172 | -0.09% |
| `check/errors` | 29,165,538 | 29,160,556 | -0.02% |
| `check/joined` | 83,564,285 | 83,504,308 | -0.07% |
| `check/forward` | 43,357,938 | 43,261,943 | -0.22% |
| `check/vars` | 28,748,642 | 28,712,655 | -0.13% |
| `check/types` | 17,366,266 | 17,368,502 | +0.01% |
| `check/shapes` | 33,398,647 | 33,369,071 | -0.09% |
| `check/faces` | 48,334,306 | 48,305,105 | -0.06% |
| `check/selects` | 37,416,529 | 37,375,328 | -0.11% |
| `check/literals` | 75,031,278 | 75,034,581 | +0.00% |
| `check/indexes` | 32,856,274 | 32,818,448 | -0.12% |
| `check/asserts` | 34,772,138 | 34,734,687 | -0.11% |
| `check/builtins` | 37,904,133 | 37,857,271 | -0.12% |
| `check/funcs` | 28,193,343 | 28,179,379 | -0.05% |
| `check/calls` | 42,700,891 | 42,677,473 | -0.05% |
| `check/bodies` | 206,311,163 | 206,817,804 | +0.25% |
| `check/closures` | 96,176,240 | 96,521,100 | +0.36% |
| `check/locals` | 186,792,772 | 187,278,482 | +0.26% |

The cases with bodies pay for the scopes kept by statement in a map
(`FileInfo::stmt_scope`) in place of blocks alone.

With local types the counts against the checker before them were:

| case | before | with local types | |
| --- | ---: | ---: | ---: |
| `check/small` | 311,616 | 311,570 | -0.01% |
| `check/table` | 37,868,288 | 37,900,873 | +0.09% |
| `check/errors` | 29,170,552 | 29,165,538 | -0.02% |
| `check/joined` | 83,593,881 | 83,563,859 | -0.04% |
| `check/forward` | 43,315,804 | 43,357,764 | +0.10% |
| `check/vars` | 28,707,396 | 28,748,606 | +0.14% |
| `check/types` | 17,375,003 | 17,366,230 | -0.05% |
| `check/shapes` | 33,352,733 | 33,398,647 | +0.14% |
| `check/faces` | 48,284,189 | 48,334,306 | +0.10% |
| `check/selects` | 37,375,028 | 37,416,529 | +0.11% |
| `check/literals` | 75,041,253 | 75,030,818 | -0.01% |
| `check/indexes` | 32,817,764 | 32,856,274 | +0.12% |
| `check/asserts` | 34,734,000 | 34,772,138 | +0.11% |
| `check/builtins` | 37,862,173 | 37,904,133 | +0.11% |
| `check/funcs` | 28,165,506 | 28,193,998 | +0.10% |
| `check/calls` | 42,672,038 | 42,701,347 | +0.07% |
| `check/bodies` | 206,406,846 | 206,311,127 | -0.05% |
| `check/closures` | 96,149,076 | 96,176,204 | +0.03% |

No old case declares a local type, and no path of them changed.

With function literals the counts against the checker before them
were:

| case | before | with function literals | |
| --- | ---: | ---: | ---: |
| `check/small` | 311,760 | 311,616 | -0.05% |
| `check/table` | 37,908,797 | 37,868,288 | -0.11% |
| `check/errors` | 29,204,569 | 29,170,552 | -0.12% |
| `check/joined` | 83,744,302 | 83,594,295 | -0.18% |
| `check/forward` | 43,382,015 | 43,315,966 | -0.15% |
| `check/vars` | 28,721,683 | 28,707,396 | -0.05% |
| `check/types` | 17,344,928 | 17,375,003 | +0.17% |
| `check/shapes` | 33,210,447 | 33,352,733 | +0.43% |
| `check/faces` | 48,008,255 | 48,284,189 | +0.57% |
| `check/selects` | 37,151,295 | 37,375,028 | +0.60% |
| `check/literals` | 75,016,566 | 75,041,220 | +0.03% |
| `check/indexes` | 32,726,997 | 32,817,764 | +0.28% |
| `check/asserts` | 34,666,315 | 34,734,000 | +0.20% |
| `check/builtins` | 37,717,718 | 37,862,173 | +0.38% |
| `check/funcs` | 27,942,445 | 28,166,711 | +0.80% |
| `check/calls` | 42,794,712 | 42,672,072 | -0.29% |
| `check/bodies` | 205,671,730 | 206,406,846 | +0.36% |

No old case writes a function literal: what moves is the inlining
around the put-off checks, whose match is a function of its own now.

With bodies of statements the counts against the checker before them
were:

| case | before | with statements | |
| --- | ---: | ---: | ---: |
| 20 rounds of `check/small` | 2,105,929 | 2,122,003 | +0.76% |
| 20 rounds of `check/table` | 250,055,843 | 252,659,893 | +1.04% |
| 20 rounds of `check/errors` | 192,487,923 | 194,937,268 | +1.27% |
| 20 rounds of `check/forward` | 282,865,251 | 288,150,506 | +1.87% |
| 20 rounds of `check/vars` | 188,466,681 | 191,216,574 | +1.46% |
| 20 rounds of `check/types` | 114,390,744 | 116,313,251 | +1.68% |
| 20 rounds of `check/shapes` | 219,582,366 | 221,395,085 | +0.83% |
| 20 rounds of `check/faces` | 319,424,317 | 320,231,395 | +0.25% |
| 20 rounds of `check/selects` | 245,754,043 | 248,206,160 | +1.00% |
| 20 rounds of `check/literals` | 498,408,966 | 500,126,542 | +0.34% |
| 20 rounds of `check/indexes` | 216,634,231 | 219,164,090 | +1.17% |
| 20 rounds of `check/asserts` | 229,179,990 | 230,947,236 | +0.77% |
| 20 rounds of `check/builtins` | 249,504,299 | 253,010,451 | +1.41% |
| 20 rounds of `check/funcs` | 184,808,782 | 186,845,723 | +1.10% |
| 20 rounds of `check/calls` | 283,098,563 | 285,119,624 | +0.71% |

What every case pays is the kind of each expression that `raw_expr`
gives back (Go's `exprKind`), the note of each local variable that a
name reads, and `binary` in two parts, the second of which (`operate`)
takes operands already checked, for `x op= y`. `check/forward`, a
chain of constants each made with an operator, pays the most.

With calls of functions the counts against the checker before them
were:

| case | before | with calls | |
| --- | ---: | ---: | ---: |
| 20 rounds of `check/small` | 2,102,809 | 2,105,943 | +0.15% |
| 20 rounds of `check/table` | 248,621,423 | 250,055,857 | +0.58% |
| 20 rounds of `check/errors` | 191,460,669 | 192,467,943 | +0.53% |
| 20 rounds of `check/forward` | 281,264,376 | 282,865,362 | +0.57% |
| 20 rounds of `check/vars` | 186,824,277 | 188,466,657 | +0.88% |
| 20 rounds of `check/types` | 114,030,864 | 114,390,758 | +0.32% |
| 20 rounds of `check/shapes` | 218,969,612 | 219,582,366 | +0.28% |
| 20 rounds of `check/faces` | 319,039,317 | 319,424,331 | +0.12% |
| 20 rounds of `check/selects` | 244,881,571 | 245,754,057 | +0.36% |
| 20 rounds of `check/literals` | 494,205,814 | 498,407,592 | +0.85% |
| 20 rounds of `check/indexes` | 214,351,279 | 216,634,245 | +1.07% |
| 20 rounds of `check/asserts` | 228,001,638 | 229,177,524 | +0.52% |
| 20 rounds of `check/builtins` | 244,480,052 | 249,504,267 | +2.06% |
| 20 rounds of `check/funcs` | 184,433,738 | 184,807,308 | +0.20% |

What every case pays is Go's `singleValue`, a look at the type of
every value that `expr` checks, and the stand-in of every operand
forgotten in `expr_internal`. The built-in calls pay more: their
arguments go through Go's `exprList` and `multiExpr` now, which ask
whether a value is a tuple, and `builtin` is no longer inlined into
`call_expr`. The place of a stand-in was first computed for every
argument (+3.0%); it is computed now only when one is made.

With function and method declarations the counts against the checker
before had been:

| case | before | with functions | |
| --- | ---: | ---: | ---: |
| 20 rounds of `check/small` | 2,098,651 | 2,102,823 | +0.20% |
| 20 rounds of `check/table` | 246,884,151 | 248,621,437 | +0.70% |
| 20 rounds of `check/errors` | 191,052,271 | 191,460,683 | +0.21% |
| 20 rounds of `check/forward` | 278,472,383 | 281,263,242 | +1.00% |
| 20 rounds of `check/vars` | 184,836,764 | 186,829,257 | +1.08% |
| 20 rounds of `check/types` | 113,209,246 | 114,030,878 | +0.73% |
| 20 rounds of `check/shapes` | 216,001,568 | 218,969,626 | +1.37% |
| 20 rounds of `check/faces` | 312,842,614 | 319,054,331 | +1.99% |
| 20 rounds of `check/selects` | 242,869,284 | 244,904,057 | +0.84% |
| 20 rounds of `check/literals` | 493,693,846 | 494,191,043 | +0.10% |
| 20 rounds of `check/indexes` | 212,305,658 | 214,341,265 | +0.96% |
| 20 rounds of `check/asserts` | 223,977,947 | 228,051,624 | +1.82% |
| 20 rounds of `check/builtins` | 242,229,112 | 244,485,048 | +0.93% |

No old case declares a function. A type declaration asks whether a
method waits for it only when one does, and the order of
initialization keeps for each declaration only how many it waits for,
not a second list; with both, the cost was up to 10% (`check/forward`)
before. What is left is the signature, which now has a place for a
receiver, and `assignable_to`, which may check declarations now, as
the inlining moves.

With built-in calls the counts against the checker before had been:

| case | before | with built-in calls | |
| --- | ---: | ---: | ---: |
| 20 rounds of `check/small` | 2,096,651 | 2,098,637 | +0.09% |
| 20 rounds of `check/table` | 246,019,111 | 246,884,137 | +0.35% |
| 20 rounds of `check/vars` | 183,964,068 | 184,836,754 | +0.47% |
| 20 rounds of `check/types` | 112,954,746 | 113,209,232 | +0.23% |
| 20 rounds of `check/shapes` | 215,649,522 | 216,001,596 | +0.16% |
| 20 rounds of `check/faces` | 312,593,054 | 312,842,600 | +0.08% |
| 20 rounds of `check/selects` | 241,832,196 | 242,869,270 | +0.43% |
| 20 rounds of `check/literals` | 491,836,093 | 493,692,767 | +0.38% |
| 20 rounds of `check/indexes` | 211,203,450 | 212,305,644 | +0.52% |
| 20 rounds of `check/asserts` | 223,683,299 | 223,977,933 | +0.13% |
| 20 rounds of `check/errors` | 190,665,425 | 191,052,299 | +0.20% |

No old case calls a built-in function. What they pay is `expr`,
which is now `raw_expr` and Go's `exclude` with the set of modes
asked for, where it was one test of the mode.

With type assertions the counts against the checker before had been:

| case | before | with assertions | |
| --- | ---: | ---: | ---: |
| 20 rounds of `check/small` | 2,097,909 | 2,096,665 | -0.06% |
| 20 rounds of `check/table` | 246,274,129 | 246,019,125 | -0.10% |
| 20 rounds of `check/vars` | 184,224,076 | 183,964,040 | -0.14% |
| 20 rounds of `check/types` | 113,097,444 | 112,954,760 | -0.13% |
| 20 rounds of `check/shapes` | 215,997,186 | 215,649,522 | -0.16% |
| 20 rounds of `check/faces` | 312,908,232 | 312,593,068 | -0.10% |
| 20 rounds of `check/selects` | 242,202,402 | 241,832,210 | -0.15% |
| 20 rounds of `check/literals` | 492,551,137 | 491,836,896 | -0.15% |
| 20 rounds of `check/errors` | 190,852,149 | 190,665,425 | -0.10% |

No old case reaches the new code: the fewer instructions are where
the compiler put the code, and say nothing.

With index and slice expressions the counts against the checker
before had been:

| case | before | with indexes | |
| --- | ---: | ---: | ---: |
| 5 rounds of `check/table` | 61,690,660 | 61,699,363 | +0.01% |
| 5 rounds of `check/vars` | 45,899,042 | 46,035,875 | +0.30% |
| 5 rounds of `check/types` | 28,169,768 | 28,307,846 | +0.49% |
| 5 rounds of `check/shapes` | 53,600,522 | 53,906,760 | +0.57% |
| 5 rounds of `check/faces` | 78,056,871 | 78,371,764 | +0.40% |
| 5 rounds of `check/selects` | 60,188,382 | 60,492,700 | +0.51% |
| 5 rounds of `check/literals` | 122,657,355 | 123,064,463 | +0.33% |
| 5 rounds of `check/errors` | 47,743,673 | 47,762,001 | +0.04% |
| 100 rounds of `check/small` | 10,527,487 | 10,543,385 | +0.15% |

What the old cases paid with indexes: `record` asks whether an
expression has a pending entry before it writes a final one, and
`kind` and the type expressions tell three more kinds apart.

With composite literals the counts against the checker before had
been:

| case | before | with literals | |
| --- | ---: | ---: | ---: |
| 20,000 constants of `check/table` | 236,299,738 | 236,762,220 | +0.20% |
| 20,000 lines of `check/vars` | 170,865,380 | 171,270,364 | +0.24% |
| 20,000 lines of `check/types` | 100,774,954 | 100,942,437 | +0.17% |
| 20,000 lines of `check/shapes` | 202,290,514 | 202,505,505 | +0.11% |
| 20,000 lines of `check/faces` | 297,360,668 | 297,568,181 | +0.07% |
| 20,000 lines of `check/selects` | 223,967,283 | 224,807,297 | +0.38% |
| 20,000 lines of `check/errors` | 182,093,230 | 183,039,870 | +0.52% |
| `check/small` | 121,814 | 121,954 | +0.11% |

What the old cases paid there is the kind of an expression: `kind` tells
two more kinds apart, and where an expression is told by its kind
that is up to 27 instructions for a line of `check/table`. The first
count was +0.57%, +0.76% and +0.83% for the table, the variables and
the errors, because `record` had lost its place inside `raw_expr`
when `element` became its second caller. Now the type for a literal
without one waits in the checker (`Checker::hint`), `element` goes
through `expr` like every caller, and `record` has one caller
again.

With selectors the counts against the checker before had been
between -0.05% and +0.02%: one more arm where an expression and a
type are told by their kind.

With interface types the counts against the checker before had been
+0.4%, +1.1%, +1.4%, +1.1%, +0.5% and +0.5% for the six cases then.
What the old cases pay there: `settle` asks before every error, every
delayed action and every declaration whether a type set was computed
meanwhile, one flag read where none was; a declared type looks at
the kind of its right-hand side to hand an interface type its name;
and `assignable_to` asks `identical` before it looks at the names, as
Go does, because that question computes type sets. The first count
was +0.9%, +2.1%, +4.6%, +4.5%, +1.3% and +0.9%. What brought it
down: `settle` and `watch` are a test in the caller and a call only
when there is work (115 instructions a line before), the types are
told the Go version only when the file changes (`Checker::told`),
entering a declaration no longer settles a second time, and the
name of a declaration goes down `defined_type` alone, so `type_expr`
has the two arguments it had. Without `settle` and `watch` at all the
counts were still +0.6 to +0.9%, which is the shape of the code.

With struct and function types the counts against the checker before
had been +0.2%, +0.4%, -0.6%, +0.5% and +0.5% for the five cases
then. What the old cases pay is `declare`, which package objects now
share with parameters: it reads the object again for its name and
writes the place from which it is seen, 20 instructions for a
declaration. The first count of `check/types` was +1.6%, because
`valid_type` went down one level for every defined type. A defined
type whose right-hand side holds no values of another type now ends
there, without a list of the types on the way.

With types the counts against the checker before had been +1.3%,
+2.6%, +0.9% and +1.2% for the four cases then, after a first count
of +3.2%, +6.3%, +1.2% and +4.8%. What brought it
down: `unalias`, `identical` and `comparable` of `gotypes` answer a
type that is no alias, two equal ids and a basic type before they
make a `Compare`; a store in which no checker declared a type has no
late cells (four allocations of `check/small`); the place of a
`, ok` value is a `Pos` and no `Option<Pos>`, which had made every
operand 8 bytes larger; and `direct_cycles` and `is_complete` ask
first whether the package declares types at all. What is left is the
kind of an object looked at in `ident` and `obj_decl`, and
`init_var`, which lost its place inside its caller when the `, ok`
form became a second caller.

`held/table` is the memory that the answer for 100,000 constants
holds: 38.9 MB here, measured as the growth of the process, against
69.9 MB of live heap for Go. A heap profile says 387 bytes for each
constant: the rows of `FileInfo`, the values of the constant
expressions, and the objects and names of the store.

What bounds a check is the arithmetic of the constants, which is
`goconstant`: in `check/table` a quarter of the constants divide a
float or multiply complex numbers. `check/small` is mostly the 2.3
microseconds of a new store. `check/joined` joins 10,000 strings in
one expression, which Go checks in quadratic time. `check/forward` is
2,000 constants that each refer to the next: 4,000 levels, so two
threads are started for fresh stacks. `check/vars` is 1,000 lines of
variables of eight kinds, 125 of them pairs, that refer to earlier and
later ones, so the order of the values is not the one of the source:
8,400 instructions for a line. `check/types` is 1,000 lines of eight
kinds: defined types, aliases of slices, arrays of pointers to the
next type, maps, channels, a type defined as another, and a variable
and a constant of a declared type with conversions. `check/shapes`
is 1,000 lines of eight kinds: three struct types with a tag, an
embedded field and fields of the types before, a function type with
`...` and named results, and four variables of such types, two with
a comparison of structs or a conversion between function types as
their value: 9,940 instructions for a line, a twentieth of them in
the allocator. A struct type makes a list of its fields and the set
of their names, and a function type the lists of its parameters and
results, 4.5 allocations for a line. Reading the fields of a struct
one at a time in `valid_type`, and not as a copied list, took 0.9 in
100 of the instructions away.

`check/faces` is 1,000 lines of eight kinds: an interface of two
methods, two interfaces that embed the ones before and add a method,
a constraint of three terms, and four variables of such types with
an assignment, a conversion and a comparison of two interfaces as
their values: 14,876 instructions and 13 allocations for a line. An
interface type makes its methods with their signatures and receivers,
and its type set a second list of the methods, sorted, and one of the
terms. The allocations are the known cost here: `gotypes` keeps each
computed type set in a cell of its own.

`check/selects` is 1,000 lines of eight kinds: two struct types, the
second with the first embedded, an interface, a struct with a
pointer to the second and the interface embedded, a variable of it,
and three variables whose values select fields at three depths,
through pointers, and a method of a value and of a type, 11
selectors on 8 lines: 11,198 instructions for a line. No function
has more than 4.4 in 100 of them: copying memory (4.4), the place
of a name in the table of names (2.7), the text of an identifier
read as UTF-8 (2.4), the search of the lookup (2.3), and the
allocator with about 5.

`check/literals` is 1,000 lines of eight kinds: two struct types,
the second with the first embedded and a slice and a map, a struct
literal by position, one by keys with a struct, a slice and a map
literal inside, a slice of structs and a map of pointers whose
elements leave their types out, an array that counts its elements at
indices, and a pointer to a slice of maps of arrays: 21 literals
with 36 constant keys and elements on 8 lines, 23,858 instructions
for a line. No function of the literals stands out. Most of a literal is
what any assignment of an untyped constant costs: each of the
constants is converted to the type of its element and its row
written again (`convert_untyped`, `update_expr_type`), and a string
constant allocates its value.

`check/builtins` is 1,000 lines of eight kinds: a slice and a map
that `make` makes, the length and capacity of the slice, a constant
of lengths, the least of three values, a complex number, a pointer
that `new` gives with a copy of the slice, and the parts of the
complex number. Each call records the function type of the built-in
function, a signature with its variables, as Go's
`recordBuiltinType` does.

`check/asserts` is 1,000 lines of eight kinds: an interface of two
methods, a struct that embeds it, a variable of the interface, an
assertion to the struct, one to a pointer to it with the value that
says whether it holds, one of `any` to the interface, a field of an
assertion, and an assertion to a struct without the methods, which
is an error. An assertion to a struct asks `gotypes` for every method
of the interface in the struct.

`under`, `unalias` and `all_basic` of `gotypes` got a short way for
basic types in this crate's first change, measured here: 263 million
instructions for 20,000 constants of the table before and 219 million
after.

## Deliberate breaks

1,234 one-line breaks of the sources, 21 of them in the module
`late` of `gotypes`, stand against the tests of the two crates on 2026-12-09: 820 fail a test (35 of them by never ending),
345 do not compile, and 69 pass. The 157 of them in `src/deep.rs`,
`src/initorder.rs`, `src/shift.rs` and `src/source.rs`, which the
change for types does not touch, were not run again. A first round of a slice
has many more that pass (170 for constants, 66 for variables, 120
for types). They are closed with packages written by hand, by leaving
out what cannot be reached yet (`src/CLAUDE.md` lists it), and with
the tests in `src/tests/words.rs`, `src/tests/order.rs` and
`src/tests/stuck.rs`. The breaks that still pass are then run against
300,000 recorded packages. That step caught six for constants, three
for variables and three for types that reasoning had called harmless,
and each has a package by hand now. Do it before explaining what
passes.

A dropped line of the late types of `gotypes` (its module `late`
and the cells of its `arena`) or of a short way mostly does not
compile, because what it leaves is dead code. So 17 breaks were made
by hand there, each one that compiles: a cell not kept, a short way
that answers wrongly, `stick` left out. All fail a test now, some
only since the tests of the late types and of every basic type were
written in `gotypes` (`../gotypes/CLAUDE.md`, "Deliberate breaks").

The 69 change nothing that can be observed:

- 12 are speed or memory alone: whether a refusal comes with its
  cause where nobody reads it (2), the sizes and the step of the fresh
  stacks (4), what `seal` lets go (2), a capacity and the start
  value of a buffer (2), the way out of `direct_cycles` for a package
  without types, and what a type declaration refers to kept as if
  it were a value, which the order of the values never reads.
- 19 are the answer for what cannot be missing: an `unwrap_or`, a
  `map_or`, an `is_some_and` or a `let else` on an id that is always
  good, and a constant conversion to a type that is not basic, which
  the caller rules out.
- 4 are words of `composite_kind` for kinds of types that cannot be
  made yet, and 5 are words of `object_kind` for kinds of variables
  that cannot be declared yet.
- 6 drop a `return` after which nothing more is reported or read:
  after an operand is made invalid in `assignment`, in `match_types`
  and for `~` (the next error would name an invalid operand, which Go
  drops), after `constant result is not representable`, after the
  type of a grey object is set in `obj_decl`, and at the end of a
  cycle report.
- 2 drop Go's reset of the operand in `expr_internal`: every caller
  hands in an invalid one, whose type nothing reads.
- 4 are flags of a row of `FileInfo` that are read only while the row
  is pending, and `last` where the type given is typed or is the
  untyped nil that stays.
- 1 is the `constraint` flag of `unmet` where `assignable_to` asks
  for a type assertion: nothing converts to `comparable` or compares
  against it one way only.
- 8 are another way to the same answer: zero never reaches the long
  way of `fits_bits` (2), the numbers of `FIRST_OBJECT` and of a row
  without a value, a word of `FOLLOW_ONS` without its first letter
  still found in the word, a comment that cannot start where
  `package` does, the file of the first `Env` before any file is
  entered, and every part of an error having a place.
- 3 are arms of `is_built` for nodes whose parents or children are
  refused first.
- 2 are the string of two billion bytes.
- 2 are the text of an operand with an invalid type. Every error that
  holds it holds the words `invalid type` past its start, and Go drops
  such an error after the first one, which there always is.
- 1 is the answer when the system gives no thread.

Three traps of the break runs, met with types:

- A worker copy filled with `tar` keeps the times of the files, so
  cargo can take a test binary built from a broken source for a fresh
  one. Touch the sources after each copy and run every worker once
  unbroken.
- A break that never ends holds a worker for the whole limit. With
  types many do (35), so the limit is 100 seconds and no more.
- A word break that drops one letter can leave the words that decide:
  ` ith invalid type` still holds `invalid type`. Break such a text
  with other words before calling its test missing.
- The tests of deep nesting start threads with large stacks. On a
  machine that is busy with a release build or callgrind beside the
  four workers they fail by themselves, and every break of that time
  counts as caught: a second round with struct types had no break
  that passed, where the first had 14. The tool now notes which test
  failed. Run a round on an idle machine, and doubt one in which
  only `deep` tests fail.

### Struct and function types

The change for struct and function types was broken on its own
lines alone, on 2026-12-09: 129 one-line breaks, 9 of them in
`gotypes`. 80 fail a test (2 by never ending), 41 do not compile and
8 pass. The first round had 14 that passed. The 8, which also pass
against 300,000 recorded packages:

- 6 are the declines for a tree that the parser does not make: `...`
  anywhere but before the type of the last parameter (3), a list of
  parameters with and without names (2), and an embedded field
  without a name.
- 1 is the arm of `is_built` for statements, whose function literal
  is refused first.
- 1 is the answer of `valid_type` for a step that was declined
  because it is nested too deep.

26 more breaks were made by hand, for what one changed line does
not reach: the place from which a parameter is seen, the parent and
the extent of the scope of a function type, the kinds of the
variables, each kind of type that `valid_type` looks into, the room
for the last field and function type in `FileInfo`. 22 fail a test,
two of them only since `src/tests/shapes.rs` was written. The 4 that
pass:

- 2 are the start of `valid_type`, Go's `asNamed`: read through an
  alias, and only for a defined type. An alias of a defined type is
  checked right before or after the type itself, which starts at the
  same type, and an alias of another type that holds itself is
  invalid before `valid_type` runs.
- 1 is speed alone: more kinds of types taking the long way of
  `valid_type`.
- 1 is memory alone: a tag kept for a field that is not there.

### Interface types

The change for interface types was broken on its own lines alone, on
2026-12-09: 168 one-line breaks, 30 of them in `gotypes`. 104 fail a
test, 57 do not compile and 7 pass. The first round had 12 that
passed. The 7, of which the six that are not speed alone also pass
against 300,000 recorded packages:

- 4 are the answer for what cannot be missing: an `is_some_and` in
  `overlap` and three in `term_error`, on types and nodes that are
  always there.
- 1 is the arm of `holds_values` for an alias. Only an alias that is
  not read to its end reaches it, and the long way gives the same.
- 1 is the number that stands for "before go1.18" in `Watch`.
- 1 is speed alone: `watch` forgetting which file it told the types
  of, so it tells them every time.

41 more breaks were made by hand, for what one changed line does not
reach: each place where `settle` runs (before an error, before a
delayed action is noted, before each one runs, before another
declaration is entered, when one is left), `watch` after a
declaration in another file, the receiver read again for each
method, the watch turned off when the check ends, `take` clearing
its flag, the two answers for unread aliases, each of the three
things a type set computation notes. All fail a test, 5 of them only
since the packages of two files at go1.12 and the tests in
`src/tests/faces.rs` and the tests `watched` of `gotypes` were
written.

What the breaks taught about packages by hand: Go reports a method
that an interface literal names twice at the moment a comparison or
conversion computes its type set, so a package that wants to see the
order of a delayed error needs another delayed error after it
(`map[[]int]int(nil)` after `interface{}(K(nil))`).

### Selectors

The change for selectors was broken on its own lines alone, on
2026-12-09: 69 one-line breaks, 11 of them in `gotypes`. 48 fail a
test, 18 do not compile and 3 pass. The first round had 7 of 73 that
passed. The 3, which also pass against 300,000 recorded packages:

- 2 are whether the lookup is told that the operand is a variable,
  in `look_up` and in `why_missing`. That decides for a method with
  a pointer for its receiver alone, and only interfaces have methods.
- 1 is the answer for what cannot be missing: the type under the
  operand in `look_up`, which is unknown only where Go does not come
  back.

44 more breaks were made by hand, for what one changed line does not
reach: each test of `selector` and the order of two of them, each
part of the rule for a name in other letters, the two halves of the
rule for a field that is a variable, the kind and the receiver of a
selection, the name as a use, each part of the function type of a
method expression, the room for the last selector in `FileInfo`, the
selection of an expression that is checked twice. 42 fail a test, 6
of them only since four packages by hand (`selected.go`) and the
tests in `src/tests/selects.rs` were written. The 2 that pass, also
against 300,000 recorded packages:

- 1 is the lookup always told that the operand is a variable, as
  above.
- 1 is the arm for a selector in `typed_along` of `src/untyped.rs`.
  A selector is never untyped, so no row of one waits for a type.
  It stands where Go has it.

What the first round showed to be unneeded is gone: Go's reset of
the type of an operand that ends invalid, which nothing reads, and
the name of the receiver for the first parameter of a method
expression, which no method of an interface has. The text of a
method expression with a named receiver and the lookup in any letter
case have tests in `gotypes` (its tests `selects`), because the
checker cannot make such a receiver yet.

### Generic methods

The change for methods with type parameters of their own was broken
on its changed lines alone, on 2026-12-13: 34 one-line breaks. 11
failed a test, 22 did not compile and 1 passed: the canon of a new
type parameter noted with no checker at work, which no checker then
reads (the condition keeps the notes from growing in the server).

### Receivers with type arguments

The change for receivers with type arguments was broken on its
changed lines alone, on 2026-12-13: 146 one-line breaks of
`src/recv.rs` and of the changed lines of the two crates, at most
two to a line. 69 failed a test, 63 did not compile, 4 did not end
and 10 passed. One of those was caught by two more packages by hand
(`genericrecvs.go`: an index in parentheses, which is no name, and
one that does not parse, which the parser reported). Two were of a
call that does nothing, `unpack` of a base type that is never an
instance, which is gone. The 7 left change nothing that can be
seen: the package of the receiver variable (no record shows it, as
before the slice), the place an instance of the receiver is made
for and that of a type parameter `_` that stands for an index that
is no name (Go's object there is in no file and no record names
it), the type a stuck instance stands for, a default for a
constraint that is never missing, and the first value of a type
that only a Deep decline reads.

### Calls of generic functions

The change for calls of generic functions was broken on its changed
lines alone, on 2026-12-13: 366 one-line breaks of the new files
(`src/funcinst.rs`, `src/funcargs.rs`) and of the changed lines of
the two crates, at most two to a line. The first round found two
mistakes, each with a package by hand now: the error of an inference
the other way round was at the left bracket, where Go has it at the
start of the expression, and the type arguments written for a
generic function among the arguments were put after those of the
callee that were written, not after all of the callee's type
parameters. On the finished checker 358 breaks: 200 failed a test,
120 did not compile, 1 did not end and 37 passed. Packages by hand
were written for those (`genericcalls.go`): generic functions with
type arguments in part as arguments, after an argument that is none
and beside another one, and a callee with a type argument in part
that does not satisfy its constraint. With them 2 more fail a test.
The 35 that pass, also on 303,181 recorded packages, change nothing
that can be seen:

- 12 are a place where Go panics or the store is full, made to go
  on: none is reached by a recorded package, and each was stuck or
  declined before.
- 6 are a default for what cannot be missing: the type of an
  argument or a parameter that is there, the result of a function
  type, `Params::of` for what is no function type, the length of
  the words of a target that fit in `u32`.
- 5 are mono: the weight of an edge from a local type, which every
  cycle through it gets from the edge into it anyway; an early
  answer for a type of the package scope, which the walk of scopes
  answers too; `<=` for `<` between the places of two objects; the
  memo of a local type left out; and a vertex without a type, which
  none is, written as one of a local type.
- 4 are where an error would go that no package reaches: the place
  of a type argument written in part (two breaks), which Go's
  inference reports before the delayed check does; the end for the
  start of a call of an instance whose type arguments are all
  written; the first file entered for a delayed check, which a
  package of one file is in.
- 2 are an argument kind of the inference the other way round (the
  target is typed, so whether it is a value is not asked), and the
  question of what is under a type parameter on the left of an
  assignment, which is asked again where the answer is used.
- 2 are the `checked` mark of a type parameter made by `construct`,
  which no checker question meets, and the note of the type set of
  an interface asked through a type parameter whose bound was read
  by the checker, which only a renamed one is not.
- 4 are the first value of a flag that only a Deep decline reads,
  the short way of `rename_tparams` for an empty list, a generic
  operand allowed as the call of a `go` statement, which is a call
  and so never a generic function, and the place that instances are
  made for left as it is after one, which each instance sets anew.

### Generic functions

The change for generic functions was broken on its changed lines
alone, on 2026-12-13: 383 one-line breaks of `src/indexset.rs` and
of the changed lines of the two crates, at most two to a line. 222
failed a test, 140 did not compile and 21 passed. Fourteen packages
by hand were written for those (`genericfuncs.go`, `imported.go`): the
shortest array of a type set as the bound of a constant index, also
with an array of no elements and a slice in the set; slices of a
type set with a string first, last and in the middle, and what a
slice of them is assigned to; a comparison whose second operand
alone is a type parameter; constants that do not fit one type of a
set, by overflow and by kind; a generic function of another package
as a value, called and as a type; constraints with a method twice
that an assignment asks first; and operands of a type with an empty
type set. With them 11 of the 21 fail a
test. Two of those were called harmless by reasoning and caught by
one record of 300,000: `new_target` asks what the types of a type
parameter's set share, which computes the type set of the
constraint, and in a file before go1.18 a conversion to the type
parameter then reports `embedding interface element` before what
its argument names. The body of a function is checked after the
constraints, so only a conversion in the signature shows it (an
array length). The 10 that pass, also on 303,091 recorded packages,
change nothing that can be seen:

- 3 are `byte` for `uint8`, which are identical, and a string of
  another kind for the type a slice of strings is taken as, of
  which only that it is a string is asked.
- 2 are another way to the same end: `<=` for `<` where the
  shortest array is kept, and going on after `no specific type`
  with no terms to go through.
- 3 are the answer for what cannot be missing: a type set that is
  not computed in `incomparable_cause`, a type without anything
  under it in `convertible_to`, and `has_empty_type_set` for a type
  that is no type parameter, which nobody asks.
- 1 is the cleanup of the type parameter that `real`, `imag` and
  `complex` make: it would give the constraint its interface, which
  is one already.
- 1 is speed alone: the short way of `specific` for a type that is
  no type parameter.

One trap: the script that compared a large file printed `all agree`
when the checker did not compile, because it only looked for the
line that counts differences. It looks for the test result now.

### Instances of aliases

The change for instances of generic aliases was broken on
2026-12-13 in 22 places: each line that `src/instances.rs` got for
an alias (the count before the instance is made, the hash before the
count, the stuck types, the invalid type, the generic type and the
name of an alias in `origin` and `counted`), and the lines of
`gotypes` that only an instance of an alias reaches and that no
checker reached before (`new_alias`, `hashes`, the alias in a
substitution, in the hash and in `Compare::open`). 20 fail the
gate's tests and 2 pass, also against 300,000 recorded packages:

- 1 is `origin` giving the instance of an alias in place of its
  generic alias: both have the same type parameters and the same
  name, and nothing else is asked of it.
- 1 is the hash of an instance of an alias written with what the
  generic alias stands for in place of what the instance stands
  for: two instances then share a hash more often, and the
  comparison that follows tells them apart.

The first round had one more that passed: the hash written without
the type arguments where their count is wrong. A package by hand
has it now, a type argument that is an alias whose right-hand side
is not read yet beside a wrong count, where Go panics before it
counts.

### Instances

The change for instances of generic types was broken on 2026-12-13:
615 one-line breaks of `src/ask.rs`, `src/cleanup.rs`,
`src/instances.rs`, `src/mono.rs` and `src/validtype.rs` and of the
changed lines of the two crates, at most two to a line. 290 failed
a test (22 of them by never ending), 235 did not compile and 90
passed. 88 of those that did not compile dropped a statement in a
function without a checker and were written again with a test of
the environment that compiles anywhere: 50 failed, 15 did not
compile and 23 passed. So 340 fail, 162 do not compile and 113
passed the first pass.

What passed was closed in three steps.

1. Code that nothing reaches is gone: the two lists of `valid_type`
   were cleared after a walk that had emptied them, a generic type
   in parentheses was taken for a panic of Go (it is `cannot use
   generic type T without instantiation` before any instance is
   made), and `expand_methods` of `gotypes` stopped at a method
   that waits for its declaration, which only a method set asks
   for and no checker does. 22 packages by hand for what reasoning
   could name (a larger type argument through each kind of type for
   `instantiation cycle`, a field of type-parameter type before the
   field that holds the type itself, an alias of an instance in a
   ring) made 10 more fail.
2. The 101 that still passed were run against 302,762 recorded
   packages (`-seed 4`), in 41 groups and one by one where a group
   failed. 13 failed there alone, one more only together with two
   others, and one needs a Go version that no record by hand had.
   Each record that caught one was shrunk to a package by hand
   (18 packages, and 3 at go1.18 to go1.20), and all 16 fail the
   gate now:
   - `Places::Absent` and the cleanup of the interface that an
     instance of a generic interface gets, and whether it is the
     checker's (three breaks): methods of one name are reported for
     each instance again, and an element that an old file may not
     have is not.
   - The type set that `TypeParam.iface` computes early (two
     breaks, the survivors of the slice before): a constraint that
     is an instance of a generic interface is computed where an
     embedded field asks what is under the type parameter.
   - A type set kept inside a computation that then needs an
     instance (three breaks, one of them only together): what was
     found in the inner one is reported once.
   - The panic for a type argument that is an alias on the way to
     its own declaration, the unpacking of the receiver's base
     type, the need that a walk through an unpacked instance notes,
     and the ring of names in `resolved` (three breaks that never
     end).
   - `unalias` in `valid_type`. Its record showed a quirk of Go: a
     walk ends at the first type that holds itself, so `type U
     struct{ b B; U }` behind a ring of `B` is never reported,
     unless an alias of `U` has it walked again. Trying the same
     with an alias of an instance (`type V = G[int]`) found a
     mistake of the checker that no large file had shown: the
     walk for the alias was skipped, because the question whether
     the declared type holds values at all was asked of the
     instance, which has no declaration. That question is asked
     once now, inside the walk.
   - `comparable` for a type that is comparable only by the
     specification needs go1.20: records by hand are at no version
     and at go1.12, and a build line never gives less than go1.21,
     so three records have a version of their own.
3. The 80 that pass, on the 302,762 records too, change nothing
   that can be seen:
   - 21 are answers for what is never there: a type without
     anything under it or without a type set where one was just
     made, a declaration or an object that the path of a cycle
     always has, a checker without a context, a type argument that
     is a tuple, the method that an instance has no place for.
   - 12 are in the sizes of `unsafe` and the cycle marks of
     `has_var_size`, in `same_kind` and in two guards of lookups,
     on lines that only moved in this change: their packages by
     hand are older and were not looked at again.
   - 9 only save time or memory: the `Walk` that the checker
     keeps, the flag that says whether a type set is held (4), the
     weight a vertex starts with, the second asking in
     `ask::type_set`, the answers of `unpack` for a type that is no
     instance (2).
   - 13 are a second way to the same end. With a checker at work a
     failed expansion sticks the types anyway (`unpack`), so the
     stick for an instance that waits for its own lock (3), for
     expansions that each made the next (4), for a type argument
     that cannot be verified, and the three in `resolved` and the
     answers behind them, cannot be told apart; without a checker
     nothing here records Go.
   - 10 put a place back that nothing reads before it is set
     again: where instances are asked for (4), which checker is at
     work (4), whether what is found is noted (2).
   - 9 are nets and what follows them: the decline for a stray
     need (4), for a method that stays without a type, for an
     interface method that is read under a substitution, for an
     expansion that is too deep and not stuck, and the type that
     is answered after the types are stuck (2).
   - 6 cannot differ in this slice: the places of an interface
     after cleanup and its cleanup (3), since no later check reads
     them; a type parameter of another package in the graph of
     `src/mono.rs`, which has no way out of its vertex; the order in
     which the parts of one type argument are walked there, which
     no ring found depends on; and identity in place of
     `identical` for the instances of a nest, which one context
     makes one type.

The run needs a watchdog: a break of the expansion in `gotypes` often makes a test
that never ends and takes all memory, and `timeout` on `cargo test`
leaves the test binary running. `/tmp/brk` had `run27.py` (one
break per run, two worker copies), `big27.py` (a group against a
large file), `ddbrk.py` (shrinks a record while the broken checker
answers differently from the whole one, with both test binaries run
directly) and `crash27.py` (finds the record on which a break
overflows the stack or hangs, by halves).

### Type parameters

The change for declarations of generic types was broken on its
changed lines alone, on 2026-12-12, in three passes. The first, 409
one-line breaks of `src/tparams.rs` and of the changed lines of the
two crates: 278 failed a test, 93 did not compile, 6 never ended and
32 passed. What passed led to a unit test (a type parameter belongs
to the package that declares it), packages by hand (a node in an
array length that is no expression, the mark for bytes that are no
UTF-8, the Go versions of a declaration and a constraint of another
package), and two pieces of code that nothing reached and that are
gone (a filter for an empty type parameter list, which the parser
never gives, and a second report of the type sets in `cleanup`). One
break that passed was the mistake about `use` above, seen as a break
before the large files showed it. The second pass, 74 breaks of the
lines that had passed or were written since: 51 failed, 12 did not
compile, 11 passed. The third, 24 breaks by hand of the lines of the
last fixes (`is_endless` and its callers, the type set inside
`settled`, the empty interface as a constraint): 18 failed, one
never ended, 5 passed.

Of the 16 that passed the last two passes, 2 went with the kept
answers of `is_endless`, which only saved time, and 4 fail since
packages by hand: methods with a generic alias as the type of the
receiver, an alias of a constraint that an older file embeds, and
interfaces with `comparable` that a file with a build line declares
and an older file converts first. The last of these was called
harmless by reasoning (`comparable` is invalid before go1.18, so the
universe's type can never be a constraint of another package in an
old file) and caught by one record of 300,000: the type set of an
interface is computed at the version of the file that asks first,
which need not be the file that wrote it.

The 10 that pass, 9 of them also on 300,000 recorded packages (two
groups of breaks that cannot meet, the caught group again one by
one), change nothing that can be seen:

- 3 let a generic operand pass where it is invalid or reported
  already: the kind of a conversion to a generic type, which only a
  statement asks and reports the same; the call of `go` and `defer`,
  whose operand `call_expr` checks itself; and the mode of the
  operand in `non_generic`, since no value has a generic type.
- 2 are the alias flag of a local type declaration, which only the
  order of the package's declarations and the receivers of methods
  read.
- 1 is the test for the universe in `is_imported`: `comparable` is
  the one constraint there, and a file that may not use it has the
  invalid type for it. (In `gotypes` the same test can be seen: the
  record above.)
- 1 is the type set of a constraint that `TypeParam.iface` computes
  early (`asked` of `gotypes`): nothing in this slice asks what is
  under a type parameter before the checks that wait have computed
  it. An array length that names a type parameter would, and is
  declined.
- 2 are in the walk of sizes: a type parameter never comes to it
  (`has_var_size` answers first), and the flag of the store only
  saves the walk.
- 1 is the net for a question that needed the constraint of a type
  parameter and was asked plainly (`take_stray`): no recorded
  package has one, which is what the net is for. It was not run on
  the large file, where it could only pass.

### Package unsafe

The change for package `unsafe` was broken on its changed lines
alone, on 2026-12-12: 318 one-line breaks of `src/unsafes.rs` and the
changed lines of the other sources of the checker. 229 failed a test,
55 did not compile and 34 passed. 86 more breaks were made by hand,
12 of them a second writing of one that did not compile: the order of
the version and the argument of each function, what each records for
its name, each result as a value that is no variable, the steps of
`Offsetof` (the parentheses, the pointer to a struct, the method, the
way through embedded fields), each step of the walk of `has_var_size`
and its kept answers, the two conversions, the embedded pointer and
the arms of `builtin`. Of the first 52 of them, 26 failed a test.

The breaks that passed led to four packages by hand (`unsafed.go`).
One has what was missing of the functions: an offset through embedded
structs, through a pointer that is no pointer to a struct, of a method
of the pointer and of a field behind a field that is too large; the
sizes of types of no bytes; `nil` as the argument of `Alignof`; a
size that is asked again once its type is declared, which is a
constant then; a cycle whose first type in the source is not the one
the walk comes back to; a size behind an alias; typed lengths that
overflow `int` and wrong lengths of `String`; the result of each
function assigned to; and packages that are named `simd` at another
path or hold a type `_simd` at another. Three are two dot imports
that bring one name, where Go names the other declaration only if it
has a place. In the end 247 one-line breaks and 66 by hand fail a
test.

The step on 300,000 recorded packages caught one break that
reasoning had called harmless: a defined type without a right-hand
side was said not to exist once its declaration is checked, and so a
walk that calls such a type of no constant size to change nothing.
`error` and `comparable` of the universe are such types, and
`unsafe.Sizeof` of a value of them is a constant. Two records of
300,000 had it, and the first package by hand has it now.

Two things were learned about where Go reports. A size inside the
declaration of its own type is mostly stopped earlier: a literal of a
type that is not complete is `invalid recursive type` from
`isComplete`, and a variable of the type in its own declaration is an
invalid cycle of a value and types, so `hasVarSize` meets a type on
the path only through a second type whose literal is complete. And a
type of another package that leads back to itself by value has an
invalid type under it once its package is checked, so the walk never
meets one twice: the list of such types is kept only so that the walk
ends as Go's would. (The second half is not the whole truth: where
something asked for the type under it first, the struct stays under
the type and its size has no end. See "Type parameters" above.)

The 16 one-line breaks and 8 by hand that pass, also on 300,000
recorded packages (two groups of breaks that cannot meet, the rest
one by one), change nothing that can be seen:

- 5 say a call is fine whose operand is invalid already: `call_expr`
  looks at the operand.
- 8 give another answer where the store, the declarations, the sizes
  or the arguments have nothing, which they always have: `Sizes` has
  a size for every type but a type parameter, and `Offsetof` has one
  argument when its count has passed.
- 4 are about the types of another package in the walk: the list is
  not popped, the whole list is the cycle, their answers are not kept
  or are overwritten. No such type is met twice, and a second walk
  gives the same answer.
- 2 change the walk for a type parameter or a field that is no struct
  on the way of an offset: no type parameter is built, and the way of
  a field leads through structs.
- 3 change an order or a test that cannot differ: `_simd` asked
  before the walk, an alias taken away from a type under a type, and
  `unsafe.Pointer` converted to itself, which is identical before.
- 2 are equal by what the universe holds: the last of one argument,
  and a function of `unsafe` without the type of its object, which is
  invalid.

### Imports

The change for imports was broken on its changed lines alone, on
2026-12-12: 281 one-line breaks of `src/imports.rs` and the changed
lines of the other sources of the checker and of `gotypes`. 145
failed a test, 108 did not compile and 28 passed. Because so many
did not compile, 89 more breaks were made by hand, 22 of them written
a second time so that they compile (a dead `&& false` or `if false`
keeps what a dropped line used): each test of a path, the answers of
the importer that are kept, each record of a name, each place and
span, the orders that stand for Go's map orders, the names of a dot
import, the hint of a selector, each case of `alternative`, the row
of positions and the directory of a file. 56 failed a test at first.

The breaks that passed led to five packages by hand (`imported.go`):
one import for each character that no path has; names, fields and
methods of another package in other letters, where the hint is the
first exported name in the order of the names and a name that is not
exported is none; imports written after the declarations that use
them; a selector that is wanted as a type and is invalid without an
error so far; and a key of a struct literal that names a method of an
embedded struct in other letters. They led to four tests in
`src/tests/imports.rs` (where an empty package stands in the row of
positions, the package of the name of an import, a package named `_`
that an importer gives, and that the name is seen in the whole file),
and two pieces were left out: a second `watch` after the importer
returns and the empty name in `unused_imports` (`src/CLAUDE.md`).
In the end 150 one-line breaks and 82 by hand fail a test.

The last two of those packages came from the step on 300,000
recorded packages, which caught two breaks that reasoning had called
harmless. `is not a type` for an invalid operand was said to be
dropped always as a follow-on error: it is the first error where the
first name of the selector is a variable that waits for itself, which
only the order of the values reports later. And the `addressable`
flag of the hint for a key of a struct literal was said to matter for
no field: the hint can be a method of the pointer of an embedded
struct.

The 21 one-line breaks and 7 by hand that pass, also on 300,000
recorded packages, change nothing that can be seen:

- 9 are short ways alone: the dots of a file with none, the end of
  `close_imports` without imports, the directory that is asked only
  of a file with imports, the packages already seen in `shared`, and
  the hint that a selector leaves for `ident`.
- 9 give another value where none can be missing: the last element
  of a path, the name of a package that is in the store.
- 4 take the end of a place for its start where only the order, the
  file or whether there is a place is asked.
- 2 add `other declaration of` for an object without a place: no
  object that can clash had none until package `unsafe` was built,
  and both fail a test since.
- 1 reports a name that a dot import declares twice with the two
  objects exchanged: only the name is printed.
- 1 goes on after `use of package q not in selector`: nothing is made
  of the name of a package after it.
- 1 closes the imports after the methods are joined to their types:
  neither reads what the other writes.
- 1 takes the hint of a selector for any name: the name looked up
  next after the first name of a selector is that name.

### Range

The change for `range` was broken on its changed lines alone, on
2026-12-12: 152 one-line breaks of `src/range.rs` and the changed
lines of `src/version.rs` and `src/built.rs`. 102 failed a test and
45 did not compile. Because so many did not compile, 44 more breaks
were made by hand: the scope and where it opens, each place and span,
which errors are soft, the record of a name, each part of what stands
for the value a range gives, each arm of `range_key_val`, each test
of `yielded`, both versions, and the order of making and declaring
the variables. 41 failed a test. No break led to a new package by
hand. The 8 that pass, also on 300,000 recorded packages, change
nothing that can be seen:

- 1 is the room the list of new variables starts with.
- 1 is the kind of the blank variable that stands for what is no
  name: it is in no scope and no identifier declares it.
- 1 is the context `assignment` for a new variable of the type the
  range gives: a value of a type always fits a variable of it, so no
  error ever names the context.
- 1 writes the arm of that case with any second part: the arm before
  has taken `true`.
- 1 is the type of the key of a range over an integer: the range
  itself is assigned, and of the type only whether it is there is
  asked.
- 1 declares each variable as soon as it is made: nothing looks a
  name up before the second is declared.
- 1 hands the range the context of the statement with its
  `fallthrough` bits: the body is a block, which drops them.
- 1 reports `cannot range over` at the range expression instead of
  the operand's, which is the same expression.

### Type switches and select

The change for type switches and `select` was broken on its changed
lines alone, on 2026-12-12: 133 one-line breaks of
`src/typeswitch.rs` and the changed lines of `src/flow.rs`,
`src/assert.rs`, `src/terminating.rs`, `src/stmt.rs`,
`src/checker.rs`, `src/built.rs` and `src/info.rs`. 81 failed a test
and 39 did not compile. Of the 13 that passed, 5 fail now on two
packages by hand (an alias of the invalid type as a case twice, a
`break` in an `if` of a clause that ends in `return`) and on a test
of the package of a clause's variable (`src/tests/switches.rs`).
Because so many did not compile, 42 more breaks were made by hand:
each scope, each place and span, the record of the name and of the
clause's variable, each part of `case_types`, the two messages of
`type_assertion`, each test of `communicates`, the context bits and
each part of the terminating rules. 37 failed a test, and of the 5
that passed 2 fail now on a package by hand (a `fallthrough` in a
type switch or `select` that ends a clause of a switch around it).
The 11 that pass, also on 300,000 recorded packages:

- 9 are trees the parser never makes: a guard that asserts a type, a
  clause of a type switch that is no case clause (2), a clause of a
  `select` that is no communication clause (2), an else that is no
  `if` or block (2), and a clause of a `select` with two values on
  the right or with a statement that is no send, assignment or
  expression (2 by hand, counted here).
- 1 is the label flag of the first `Env`, before any file is
  entered.
- 1 hands the label of a `select` to the test of whether a clause
  ends: a `break` with that label is found by `has_break` right
  after.

One trap: the hand packages added during the round are not in the
five large files, which were recorded before. The gate's files hold
them.

### Labels

The change for labels was broken on its changed lines alone, on
2026-12-11: 177 one-line breaks of `src/labels.rs`,
`src/terminating.rs` and the changed lines of `src/stmt.rs`,
`src/flow.rs`, `src/built.rs` and `src/checker.rs`. 124 failed a test
(2 by never ending) and 39 did not compile. Of the 14 that passed,
one fails on a package by hand now (a `break` with a label of its
own in a loop). The 13 that pass, also on 300,000 recorded packages:

- 6 are the type switch, `select` and `range` as the target of a
  `break` or `continue` with a label, the walk into their bodies, and
  `stmt` declining them: none is built.
- 1 is the answer for a label that is not in the store: every label
  of the scope is.
- 2 are `has_break` of a clause told the implicit `break` counts: a
  clause is reached only inside a switch, where it does not.
- 3 are trees the parser never makes: a branch of another token, a
  switch clause that is no case clause.
- 1 is `labels` run for every body from the start: a body without a
  label finds nothing.

### Control flow

The change for control flow was broken on its changed lines alone,
on 2026-12-11: 220 one-line breaks of `src/flow.rs`,
`src/terminating.rs`, `src/stmt.rs`, `src/comparison.rs`,
`src/built.rs` and `src/info.rs`. 140 failed a test and 51 did not
compile. Of the 29 that passed, 16 fail on packages by hand added to
`flows.go` (a negative and a large duplicate case, a case that does
not compare, a non-comparable switch value with cases, breaks in a
clause or an else, a fallthrough nested in the last clause, a
labelled break and a `goto`, which are declined). The 13 that pass,
also on 300,000 recorded packages:

- 5 drop the error for a tree the parser never makes: an else that is
  no `if` or block, a clause that is no case clause.
- 3 change the type switch bits, which nothing sets yet.
- 2 give the missing tag another constant value, which no answer
  shows: only the case values are compared and recorded.
- 2 keep a duplicate case among the seen ones: the earlier one is
  found first all the same.
- 1 answers `true` for a comparison of two constants that cannot be
  compared, which the comparison reports before.

### Local types

The change for local types was broken on its changed lines alone, on
2026-12-11: 13 one-line breaks of `src/local.rs`, `src/ident.rs`,
`src/checker.rs` and `src/built.rs`. 8 fail a test, 3 of them by
never ending, 2 do not compile and 3 passed. Two of those were a guard
that kept a function from referring to a local type, as Go's
`objMap` does: a local type waits for nothing, so the order of the
values passes it by either way, and the guard is gone. The one that
passes makes the declaration grey before `on_path` does the same.

### Function literals

The change for function literals was broken on its changed lines
alone, on 2026-12-11: 39 one-line breaks of `src/built.rs`,
`src/cycles.rs`, `src/delayed.rs`, `src/funcs.rs`, `src/literals.rs`,
`src/shift.rs` and `src/stmt.rs`. 31 fail a test, 2 do not compile
and 6 passed. A package by hand for the ring of names that Go walks
until its stack overflows (`stated.go`) closed one, 300,000 recorded
packages caught another (the file of a put-off type set), and a
package by hand whose put-off checks are run after another file holds
that. The 4 that pass:

- 3 leave out entering the file of a put-off map key, embedded field
  or receiver: the check put off before it in the same declaration
  has entered that file already.
- 1 says a type is complete after a ring of names: the package is
  declined there, and nothing of its answer is read.

### Bodies of statements

The change for bodies of statements was broken on its own lines
alone, on 2026-12-11: 370 one-line breaks of `src/stmt.rs`,
`src/assignments.rs`, `src/local.rs` and the changed lines of
`src/expr.rs`, `src/call.rs`, `src/binary.rs`, `src/ident.rs`,
`src/unary.rs`, `src/built.rs`, `src/builtins.rs`, `src/delayed.rs`,
`src/decl.rs`, `src/resolve.rs`, `src/checker.rs` and
`src/scope.rs`. 254 fail a test (one by never ending), 61 do not
compile and 55 passed in the first round. Three packages by hand
(`stated.go`: assignments that fail and what they leave unused, `++`
and `--` of constants that overflow, arguments of calls that fail;
the errors of a constant that inherits its value; control flow and
local types) closed 18 of them. Of the 37 left, 300,000 recorded
packages caught 4, which two more packages by hand hold now: what a
declaration puts off is reported before what it declares twice, and
a call of something invalid with no error before is a statement all
the same. The 33 that pass:

- 5 are an answer for what is always there: the object of a scope,
  the scope of a child, the id of a built-in function.
- 6 are the values of a spread or `, ok` assignment, whose first and
  last are both valid or both not, and whose stand-ins say `, ok`
  wherever two values are compared.
- 4 change the kind of an invalid expression, or whether a send
  reads its invalid channel: Go drops the follow-up error with
  `invalid operand` after the first, and such an expression has one.
- 3 are syntax the parser never makes: an assignment without a left
  side, an unknown assignment operator, a declaration statement of a
  function.
- 3 are early ends that change nothing: `process_delayed` with
  nothing to do, and the end after `no new variables`.
- 2 are the kind of the type expression of a statement, which is
  reported as no expression first.
- 2 are the first or last result for whether results are named: all
  are named or none.
- 2 are the kind of variables that are never written out: those of
  a `, ok` tuple and the stand-in for a name that fails in `:=`.
- 2 leave out `new_target` in an assignment: no type is declared
  after bodies are checked, and no generic function is built.
- 1 is the sort of unused variables, which a scope gives in the
  order of the source already.
- 1 is the start value of the kind in `raw_expr`, always written.
- 1 is a group of one in `var_decl`, which `init_vars` answers alike.
- 1 is the arm of `stmt_built` for control flow: `stmt` declines it
  too.

### Calls of functions

The change for calls of functions and of `append` was broken on its
own lines alone, on 2026-12-11: 187 one-line breaks of
`src/arguments.rs`, `src/appends.rs` and the changed lines of
`src/call.rs`, `src/builtins.rs`, `src/expr.rs`, `src/assign.rs`,
`src/operand.rs`, `src/selector.rs`, `src/index.rs` and
`src/makes.rs`. 140 fail a test, 30 do not compile and 17 passed in
the first round. They were closed with two packages by hand
(`invoked.go`: the call as the expression of each value of the only
argument, the names of the third and later results, a selector that
fails as an argument) and by taking out what nothing could show: the
flag of `multi_expr` that says a value came with its `, ok` (the
stand-in says it), one parameter less counted for too few arguments,
and the error value of a call of cgo. The 5 that pass:

- 1 is `byte` and `uint8` for the element of `[]byte` in `append`:
  the two are identical.
- 1 is the cause asked for in the special case of `append`: speed
  alone.
- 1 is the early end of `arguments` without arguments: speed alone.
- 2 are an answer for what cannot be missing: the first value of
  `multi_expr`, of which there is always one, and the id of a
  built-in function.

### Function and method declarations

The change for function and method declarations was broken on its
own lines alone, on 2026-12-11: 260 one-line breaks of `src/funcs.rs`
and the changed lines of `src/signature.rs`, `src/initorder.rs`,
`src/selector.rs`, `src/decl.rs`, `src/assign.rs`, `src/built.rs`,
`src/delayed.rs`, `src/ident.rs`, `src/assert.rs`, `src/resolve.rs`,
`src/cycles.rs`, `src/checker.rs`, `src/declinfo.rs` and
`src/typexpr.rs`. 164 fail a test (5 by never ending), 65 do not
compile and 31 pass. The first round had 55 that passed. They were
closed with packages by hand (`methods.go`): two receivers, a method
found by a selector before its declaration is checked (through an
alias to a pointer too), a method declared twice, the names cgo
makes, each way an assignment, a comparison, an assertion and a
conversion declare methods while they ask for them, `iota` in the
signature of a function that a constant refers to, and what a
signature refers to in the order of initialization. 10 more breaks
of `Walk::consolidate` and `lookup_impl` of `gotypes`, run against
the tests of both crates, left 3 that pass after one more package
(a pointer method that a value lacks). The 35 then left were run
against 300,000 recorded packages, which caught 4: a third method of
one name, `uintptr` under a receiver's type, and a value of
`comparable` converted to a struct that is not strictly comparable
(packages by hand now). The 31 that pass:

- 8 are the references of functions in the order of initialization
  (`add_decl_dep` for a function or a method, `deps` and `succ`,
  sorting and filtering them): a function refers to nothing until
  bodies are checked.
- 6 are a test whose other side cannot be: a field without a place,
  a type name, an object, a file or a declaration that cannot be
  found.
- 3 are the skip of a field named `_` in `check_field_uniqueness`: no
  method of that name is joined to a type.
- 3 are the `...` of a parameter that is not the last: the parser
  never leaves one in the tree.
- 2 are `unsafe.Pointer` and file names that begin with `_cgo_`: no
  package imported `unsafe` then (the receiver of a pointer of
  `unsafe` fails a test since it is built), and the recorder names
  its files `a.go`, `b.go` and on.
- 2 are the file entered for a receiver and for a body: the check of
  the type of the receiver or result, put off just before, entered it.
- 2 are `any_method`, which only saves time, 1 the start of the
  function's scope (the position of `func` either way), 1 a statement
  that is not a block (none is built), 1 `dedup` of references, 1 a method
  without a type after it is declared, and 1 a base whose underlying
  type is unknown.
- Of `gotypes`: the search for the same type before an identical one
  (Go's map is read in no order), and the `truncate` of the types left
  at the end, which are then found twice and collide as the one marked
  `multiples` would.

### Built-in calls

The change for calls of built-in functions was broken on its own
lines alone, on 2026-12-11: 429 one-line breaks of `src/builtins.rs`,
`src/makes.rs`, `src/numbers.rs`, the changed lines of `src/call.rs`,
`src/assign.rs`, `src/expr.rs`, `src/unary.rs`, `src/version.rs`,
`src/index.rs`, `src/checker.rs` and `Builtin::arity` of `gotypes`.
320 fail a test (1 by never ending), 82 do not compile and 27 pass.
The first round had 50 that passed. They were closed with a package
by hand of what the breaks asked for (`called.go`: the call flag
reset and restored around `len`, `len` of `[0]int`, `make` with equal
sizes, `copy` into `[]byte` from what is no string, untyped shifts
in `complex`, `real`, `imag` and `min`, a call with no value that is
selected, indexed or called) and two lines that nothing read: Go's
`x.expr = call`, which `raw_expr` writes for every expression, and the
mode of `print` before `no_value` writes it. Of the 28 then left,
300,000 recorded packages caught one, `imag(nil)` (a package by hand
now). The 27 that pass, also against 300,000 recorded packages:

- 6 are a `return false` that becomes `return true`, or is dropped,
  where `x` is invalid already: `call_expr` makes it invalid in either
  case, and `min` goes on to rows that an invalid operand never
  writes.
- 6 are the answer for an argument that the count of the arguments
  guarantees (a `let else`).
- 4 are the start value of `Env::call_or_recv`: `len` and `cap` set it
  before they read it.
- 2 are the kinds of the variables of the function type that is
  recorded for a built-in function: its text does not show them.
- 2 are `byte` and `uint8` for the element of `[]byte` in `copy`:
  the two are identical.
- 2 are the `last` flag of `update_expr_type` for the arguments of
  `min` and `max`, and 1 the mode `Variable` for `Value` in `fold`,
  which the end of `extreme` writes again.
- 2 are an error of `len` and `make` for a type that has no
  underlying type yet: `is_complete` reports such a type before.
- 1 is the arm of `by_name` for `append` and the functions of
  `unsafe`, which nothing reached then.
- 1 is the cause asked for in the special case of `copy`: speed
  alone.

### Type assertions

The change for type assertions was broken on its own lines alone, on
2026-12-10: 44 one-line breaks of `src/assert.rs` and the changed
lines of `src/built.rs`, `src/expr.rs` and `src/typexpr.rs`. 34 fail
a test, 8 do not compile and 2 pass, also against 1,309,150 recorded
packages:

- 1 is the cause of an impossible assertion where `missing_cause`
  has none. Go panics for the text there only for instances and type
  parameters, which no checked package has.
- 1 is the arm of `typ_internal` for an assertion, Go's default case.
  The parser puts no assertion where a type is read.

### Index and slice expressions

The change for index and slice expressions was broken on its own
lines alone, on 2026-12-10: 141 one-line breaks in `src/index.rs`
and the changed lines of `src/typexpr.rs`, `src/structs.rs`,
`src/assign.rs`, `src/expr.rs`, `src/info.rs` and `src/untyped.rs`.
121 fail a test, 11 do not compile and 9 pass. The first round had
32 that passed. They were closed with five packages by hand (what a
pointer points to and the elements of a map must be complete, the
default of a missing first and last index, a constant 0 below an
index before it) and by taking out what nothing reaches: a valid
type from a type with type arguments, the test of a low index above
0 before the pair loop, the indices that the parser always gives,
a pointer to a pointer as an embedded field, and a final record kept
behind a pending one. Of the 9, 300,000 recorded packages caught 3,
all one test: the type of what is indexed must be complete, which
only `type Z19 [][[]Z19{}[0][0]]int` of Go's own tests shows (a
package by hand now). The 6 that pass:

- 2 are equivalent loops in `swapped`: the third index has nothing
  after it, and an index is never below itself.
- 1 is the length of a constant string that is no string.
- 1 is the decline of an index list that the parser gives with
  fewer than two indices.
- 1 is the slot of an expression, which every expression has.
- 1 is Go's `isGeneric` question in `instantiated_type`, which
  reads an alias that is already read.

### Composite literals

The change for composite literals was broken on its own lines alone,
on 2026-12-09: 214 one-line breaks, 9 of them in `gotypes`. 144 fail
a test (3 by never ending), 53 do not compile and 17 pass. The first
round had 19 that passed: 300,000 recorded packages caught two, and
each has a package by hand now (an element that is no expression is
assigned nothing, and an index past the end of an array that is met
twice is no duplicate). The 17, of which the 14 outside the bound
of the walk also pass against 300,000 recorded packages:

- 4 are the numbers of the bound in `Walk::descend` of `gotypes`.
  No walk that ends comes near it.
- 3 are whether the lookup is told that the operand is a variable,
  in `why_missing` and in `key_field` (2), as with selectors.
- 2 are which negative number stands for "no length": the length
  that `indexed_elts` gets for a slice and the length of `[...]T`
  before its elements are counted.
- 2 were a reset of the operand in `element`, which then called
  `composite_lit` itself. That is gone: the type for the literal
  waits in the checker and `element` goes through `expr`.
- 2 are the answer for what cannot be missing: the type under the
  type of a literal in `no_literal` and the object of a field in
  `key_field`.
- 2 are keys that no key type holds: the answer of `is_duplicate`
  for a whole number that is kept as a float, and the bits of a part
  of a complex number that is no `float64`.
- 1 is `is_elem` for a literal without any type. It is read for the
  words of a type that is reported, and the invalid type is not.
- 1 is which of `true` and `false` a boolean key is noted as.

70 more breaks were made by hand, for what one changed line does not
reach: the completeness test, the pointer that a hint stands for,
each part of `[...]T` (the open array, its element type as the type
of a variable, the count, the record of the type), the elements of
a type without literals and their keys, the mode of a literal, the
record of a literal without a type, each rule of the indices (the
count that wraps, the highest index, an index that is no constant
or not valid), the order of value and key in a struct literal,
`too many` and `too few` and where they stand, the key as a use,
each of the three ways two keys of a struct meet in `Visited`, the
Go version and the pointer on the way of a promoted field, each
`continue` of a map literal, the keys by type, each kind of `Key`,
the hint of keys and elements, the hint taken by its literal and
left for no other expression, `&(T{})`, and the walk that ends
without `stick`. 67 fail a test, 3 of them only since two packages
by hand were written (an index that was met before the ones below
it, an index that is no constant among indices that are, and a
constraint as the element type of `[...]T`). The 3 that pass:

- 1 is a variable index asked for its sign and its size: its value
  is unknown, and the unknown value passes both.
- 1 is speed alone: every index kept in the set, and none in the
  count of the indices from 0 on.
- 1 is the values of the shared keys not kept (`Keys::kept`). They
  are kept so that the place of a number is not given to another
  while the literal is checked. In every test such a value was held
  somewhere else too.

One more break by hand passed and showed an arm that nothing
reaches, which is gone: the place of a whole number past 64 bits of
the kind of integers as a key. No integer type holds such a number,
and as a float it is a fraction.
