# crates/gocheck

The type checker of Go packages: a port of the checker of Go's
`go/types`, at Go 1.27, on the types of `gotypes`. gopls gets nearly
everything it shows from the checker: diagnostics, hover, completion,
references. So the answer for a package is held to Go's own answer:
every error with its code and place, and what every expression and
identifier is.

The checker is built in slices. So far it checks packages of
constant, variable and type declarations (types without type
parameters, made of names, pointers, arrays, slices, maps and
channels) and declines every other package, so that it never gives
half an answer. Nothing calls it yet: the server needs struct types
and functions first.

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
  not asked about, `written.go` has the packages written by hand and
  `typed.go` those with type declarations, `random.go` makes random
  ones and edits them, and `corpus.go` reads the constant
  declarations of Go's own source for them, and the variable and
  type declarations that are in the slice. It is its own Go module.
  Nothing in the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 2,050 packages, in
`src/tests/recorded.tsv`, without needing Go: 425 packages written by
hand, each at two Go versions, and 1,200 random ones. After a change,
compare on large recorded files too:

```sh
cd crates/gocheck/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go build -o /tmp/gocheck-rec .
/tmp/gocheck-rec -n 100000 > /tmp/gocheck.tsv
/tmp/gocheck-rec -n 300000 -seed 2 > /tmp/gocheck2.tsv
GOCHECK_FIXTURES=/tmp/gocheck.tsv cargo test --release -p gocheck --lib a_recorded_file
```

Go takes 12 seconds for 100,000 packages and the comparison 6. Three
random packages of four declare variables too, and two of three of
those declare types. A large run draws on the declarations of the Go
tree at `runtime.GOROOT()`. After changing the recorder, record the
gate's file again:

```sh
/tmp/gocheck-rec -gate > ../../src/tests/recorded.tsv
```

`RECORDED_SHORTEST=/tmp/short.tsv` on the comparison writes the
shortest record that differs. `-run "check v= <words>"` prints Go's
whole answer for it, and the test `one_package_in_full` the Rust one
(`src/tests/CLAUDE.md`).

On 2026-12-09, with types in the slice, all 1,304,070 answers of the
two commands above and of three more files of 300,000 (`-seed 3` to
`5`) agreed. Go answered 1,225,792 of the packages in full, 565,731
of which declare types. 71,991 are `unbuilt` on both sides, 6,202
are `endless` and 85 are `panic` (see below).

The random runs with types found more mistakes than those of the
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
for a package that also calls something named like a built-in
function: nobody knows whether Go would have reached that call. A
recording that hangs has met a new way for Go never to end: find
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
| `check/small` | 6,781 | 14,080 | 2.1 |
| `check/table` | 852,249 | 4,607,199 | 5.4 |
| `check/errors` | 619,077 | 3,736,797 | 6.0 |
| `check/joined` | 5,191,492 | 1,299,204,949 | 250 |
| `check/forward` | 2,532,525 | 9,554,671 | 3.8 |
| `check/files` | 3,804,638 | 21,385,782 | 5.6 |
| `check/vars` | 653,028 | 4,982,185 | 7.6 |
| `check/types` | 328,375 | 2,632,657 | 8.0 |

The highest of the five medians was up to 40 in 100 above the lowest
here and up to 79 in 100 for Go, so a difference of a few in 100
between two tables says nothing. What a change costs the old cases is
counted in instructions (callgrind, a scratch crate for each side
that runs one case, minus a run of no rounds), against the checker
before types:

| case | before | with types | |
| --- | ---: | ---: | ---: |
| 20,000 constants of `check/table` | 231.8 million | 234.7 million | +1.3% |
| 20,000 lines of `check/vars` | 164.1 million | 168.4 million | +2.6% |
| `check/errors` | 17.51 million | 17.68 million | +0.9% |
| `check/small` | 119,590 | 121,073 | +1.2% |

The first count was +3.2%, +6.3%, +1.2% and +4.8%. What brought it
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
and a constant of a declared type with conversions.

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
