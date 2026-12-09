# crates/gocheck

The type checker of Go packages: a port of the checker of Go's
`go/types`, at Go 1.27, on the types of `gotypes`. gopls gets nearly
everything it shows from the checker: diagnostics, hover, completion,
references. So the answer for a package is held to Go's own answer:
every error with its code and place, and what every expression and
identifier is.

The checker is built in slices. So far it checks packages of
constant, variable and type declarations (types without type
parameters, made of names, pointers, arrays, slices, maps, channels,
structs and functions) and declines every other package, so that it
never gives half an answer. Nothing calls it yet: the server needs
interface types, selectors and functions first.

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
  `check.go` runs the checker and writes its answer, `built.go` is
  the rule of what the Rust checker checks and of the packages Go is
  not asked about, `written.go` has the packages written by hand,
  `typed.go` those with type declarations and `shaped.go` those with
  struct and function types, `random.go` makes random ones and edits
  them, `shapes.go` writes their struct and function types, and
  `corpus.go` reads the constant
  declarations of Go's own source for them, and the variable and
  type declarations that are in the slice. It is its own Go module.
  Nothing in the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 2,244 packages
without needing Go: 522 packages written by hand, each at two Go
versions, in `src/tests/recorded.tsv`, and 1,200 random ones in
`src/tests/random.tsv`. They are two files because a file that a
test includes may not pass a million bytes. After a change, compare
on large recorded files too:

```sh
cd crates/gocheck/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go build -o /tmp/gocheck-rec .
/tmp/gocheck-rec -n 100000 > /tmp/gocheck.tsv
/tmp/gocheck-rec -n 300000 -seed 2 > /tmp/gocheck2.tsv
GOCHECK_FIXTURES=/tmp/gocheck.tsv cargo test --release -p gocheck --lib a_recorded_file
```

Go takes 25 seconds for 100,000 packages and the comparison 8. Three
random packages of four declare variables too, two of three of those
declare types, and two of three of those write struct and function
types. A large run draws on the declarations of the Go tree at
`runtime.GOROOT()`. After changing the recorder, record the gate's
files again:

```sh
/tmp/gocheck-rec -gate hand > ../../src/tests/recorded.tsv
/tmp/gocheck-rec -gate random > ../../src/tests/random.tsv
```

`RECORDED_SHORTEST=/tmp/short.tsv` on the comparison writes the
shortest record that differs. `-run "check v= <words>"` prints Go's
whole answer for it, and the test `one_package_in_full` the Rust one
(`src/tests/CLAUDE.md`).

On 2026-12-09, with struct and function types in the slice, all
1,305,220 answers of the two commands above and of three more files
of 300,000 (`-seed 3` to `5`) agreed. Go answered 1,230,099 of the
packages in full, 490,782 of which write a struct or a function
type. 70,599 are `unbuilt` on both sides, 4,371 are `endless` and 151
are `panic`, 19 of them with `unbuilt` as a second answer (see
below).

The random runs with struct and function types found no mistake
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

The recorder found three bugs of `go/types` at Go 1.27
(`src/CLAUDE.md`, "Where Go does not come back"). It does not ask Go
about a package whose type declarations name each other in a ring
through parentheses (`namesRing` in `built.go`), because Go may never
end there, and writes `endless`. It catches a panic of the checker
and writes `panic`, and `panic`, `or` and `unbuilt` on three lines
for a package that also has what the Rust checker declines when it
reaches it (`mayDecline` in `built.go`: a call of something named
like a built-in function or of what may be a value of a function
type, a struct tag that is no UTF-8): nobody knows whether Go would
have reached that place. A recording that hangs has met a new way for Go never to end: find
the package and widen the rule.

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

Lowest medians of five runs each, taken in turn on 2026-12-09 on an
idle machine, in nanoseconds for one check:

| case | Rust | Go 1.27 | Go / Rust |
| --- | ---: | ---: | ---: |
| `check/small` | 6,833 | 14,101 | 2.1 |
| `check/table` | 846,856 | 4,299,653 | 5.1 |
| `check/errors` | 617,583 | 3,474,454 | 5.6 |
| `check/joined` | 6,101,938 | 1,298,905,034 | 213 |
| `check/forward` | 2,759,510 | 10,769,162 | 3.9 |
| `check/files` | 3,778,266 | 20,986,286 | 5.6 |
| `check/vars` | 665,022 | 4,700,626 | 7.1 |
| `check/types` | 322,558 | 2,645,409 | 8.2 |
| `check/shapes` | 643,490 | 5,689,246 | 8.8 |

The highest of the five medians was up to 54 in 100 above the lowest
here and up to 37 in 100 for Go, so a difference of a few in 100
between two tables says nothing. What a change costs the old cases is
counted in instructions (callgrind, a scratch crate for each side
that runs one case, minus a run of no rounds), against the checker
before struct and function types:

| case | before | with structs and functions | |
| --- | ---: | ---: | ---: |
| 20,000 constants of `check/table` | 234.6 million | 235.2 million | +0.2% |
| 20,000 lines of `check/vars` | 168.5 million | 169.2 million | +0.4% |
| 20,000 lines of `check/types` | 99.5 million | 98.9 million | -0.6% |
| 3,000 lines of `check/errors` | 26.40 million | 26.53 million | +0.5% |
| `check/small` | 107,521 | 108,068 | +0.5% |

What the old cases pay is `declare`, which package objects now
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
70.3 MB of live heap for Go. A heap profile says 387 bytes for each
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
