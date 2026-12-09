# crates/gocheck

The type checker of Go packages: a port of the checker of Go's
`go/types`, at Go 1.27, on the types of `gotypes`. gopls gets nearly
everything it shows from the checker: diagnostics, hover, completion,
references. So the answer for a package is held to Go's own answer:
every error with its code and place, and what every expression and
identifier is.

The checker is built in slices. So far it checks packages of constant
and variable declarations and declines every other package, so that
it never gives half an answer. Nothing calls it yet: the server needs
types and functions first.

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
  the rule of what the Rust checker checks, `written.go` has the
  packages written by hand, `random.go` makes random ones and edits
  them, and `corpus.go` reads the constant declarations of Go's own
  source for them, and the variable declarations that are in the
  slice. It is its own Go module. Nothing in the gate builds
  it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 1,678 packages, in
`src/tests/recorded.tsv`, without needing Go: 239 packages written by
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
random packages of four declare variables too. A large run draws on
the declarations of the Go tree at `runtime.GOROOT()`. After changing the recorder, record the gate's
file again:

```sh
/tmp/gocheck-rec -gate > ../../src/tests/recorded.tsv
```

`RECORDED_SHORTEST=/tmp/short.tsv` on the comparison writes the
shortest record that differs. `-run "check v= <words>"` prints Go's
whole answer for it, and the test `one_package_in_full` the Rust one
(`src/tests/CLAUDE.md`).

On 2026-12-09, with variables in the slice, all 400,956 answers of
the two commands above agreed, 16,217 of them `unbuilt` on both sides,
and about 242,000 of the packages that were checked declare variables. The
first run with variables found one mistake: the code of a value that
does not implement the interface it is assigned to.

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
| `check/small` | 6,656 | 13,432 | 2.0 |
| `check/table` | 843,123 | 4,617,311 | 5.5 |
| `check/errors` | 610,133 | 3,485,834 | 5.7 |
| `check/joined` | 6,307,886 | 1,313,394,784 | 208 |
| `check/forward` | 2,742,450 | 13,197,251 | 4.8 |
| `check/files` | 3,721,463 | 21,329,560 | 5.7 |
| `check/vars` | 639,260 | 4,980,272 | 7.8 |

The highest of the five medians was up to 62 in 100 above the lowest
here and up to 60 in 100 for Go: the machine was less quiet than for
the table of the first change, whose times were 1 to 17 in 100 lower.
The checker before variables, run in turn with this one, was within 7
in 100 of it in every case, ahead in three and behind in three, and
the instructions counted for 20,000 constants are 218.5 million
against 218.8 million before.

`held/table` is the memory that the answer for 100,000 constants
holds: 38.8 MB here, measured as the growth of the process, against
70.0 MB of live heap for Go. A heap profile says 387 bytes for each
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
7,940 instructions for a line.

`under`, `unalias` and `all_basic` of `gotypes` got a short way for
basic types in this crate's first change, measured here: 263 million
instructions for 20,000 constants of the table before and 219 million
after.

## Deliberate breaks

994 one-line breaks of the sources were run against the tests of the
crate on 2026-12-09: 681 fail a test (9 of them by never ending), 253
do not compile, and 60 pass. A first round of a slice has many more
that pass (170 for constants, 66 for variables). They are closed with
packages written by hand, by leaving out what cannot be reached yet
(`src/CLAUDE.md` lists it), and with the tests in `src/tests/words.rs`
and `src/tests/order.rs`. The breaks that still pass are then run
against 300,000 recorded packages. That step caught six for constants
and three for variables that reasoning had called harmless, and each
has a package by hand now. Do it before explaining what passes.

The 60 change nothing that can be observed:

- 10 are speed or memory alone: whether a refusal comes with its
  cause where nobody reads it (2), the sizes and the step of the fresh
  stacks (4), what `seal` lets go (2), and a capacity and the start
  value of a buffer (2).
- 12 are the answer for what cannot be missing: an `unwrap_or`, a
  `map_or`, an `is_some_and` or a `let else` on an id that is always
  good, and a constant conversion to a type that is not basic, which
  the caller rules out.
- 8 are words of `composite_kind` for kinds of types that cannot be
  made yet, and 5 are words of `object_kind` for kinds of variables
  that cannot be declared yet.
- 4 drop a `return` after which nothing more is reported: after an
  operand is made invalid in `assignment`, in `match_types` and for
  `~` (the next error would name an invalid operand, which Go drops),
  and after `constant result is not representable`.
- 2 drop Go's reset of the operand in `expr_internal`: every caller
  hands in an invalid one, whose type nothing reads.
- 4 are flags of a row of `FileInfo` that are read only while the row
  is pending, and `last` where the type given is typed or is the
  untyped nil that stays.
- 1 is the `constraint` flag of `unmet` where `assignable_to` asks
  for a type assertion: nothing converts to `comparable` or compares
  against it one way only.
- 9 are another way to the same answer: nil compared with what has no
  nil is only `nil == nil`, zero never reaches the long way of
  `fits_bits`, the numbers of `FIRST_OBJECT` and of a row without a
  value, a word of `FOLLOW_ONS` without its first letter still found
  in the word, a comment that cannot start where `package` does, the
  file of the first `Env` before any file is entered, and every part
  of an error having a place.
- 2 are arms of `is_built` for nodes whose parents are refused first.
- 2 are the string of two billion bytes.
- 1 is the answer when the system gives no thread.
