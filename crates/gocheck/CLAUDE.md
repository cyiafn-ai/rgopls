# crates/gocheck

The type checker of Go packages: a port of the checker of Go's
`go/types`, at Go 1.27, on the types of `gotypes`. gopls gets nearly
everything it shows from the checker: diagnostics, hover, completion,
references. So the answer for a package is held to Go's own answer:
every error with its code and place, and what every expression and
identifier is.

The checker is built in slices. So far it checks packages of constant
declarations and declines every other package, so that it never gives
half an answer. Nothing calls it yet: the server needs variables,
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
  source for them. It is its own Go module. Nothing in the gate builds
  it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 1,516 packages, in
`src/tests/recorded.tsv`, without needing Go: 158 packages written by
hand, each at two Go versions, and 1,200 random ones. After a change,
compare on large recorded files too:

```sh
cd crates/gocheck/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go build -o /tmp/gocheck-rec .
/tmp/gocheck-rec -n 100000 > /tmp/gocheck.tsv
/tmp/gocheck-rec -n 300000 -seed 2 > /tmp/gocheck2.tsv
GOCHECK_FIXTURES=/tmp/gocheck.tsv cargo test --release -p gocheck --lib a_recorded_file
```

Go takes 12 seconds for 100,000 packages and the comparison 6. A
large run draws on the constant declarations of the Go tree at
`runtime.GOROOT()`. After changing the recorder, record the gate's
file again:

```sh
/tmp/gocheck-rec -gate > ../../src/tests/recorded.tsv
```

`RECORDED_SHORTEST=/tmp/short.tsv` on the comparison writes the
shortest record that differs. `-run "check v= <words>"` prints Go's
whole answer for it, and the test `one_package_in_full` the Rust one
(`src/tests/CLAUDE.md`).

On 2026-12-09 all 400,632 answers of the two commands above agreed,
20,999 of them `unbuilt` on both sides. The first runs found six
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
| `check/small` | 6,582 | 12,834 | 1.9 |
| `check/table` | 818,550 | 4,501,492 | 5.5 |
| `check/errors` | 578,933 | 3,545,917 | 6.1 |
| `check/joined` | 5,208,278 | 1,264,158,210 | 243 |
| `check/forward` | 2,473,866 | 12,354,453 | 5.0 |
| `check/files` | 3,655,257 | 19,531,552 | 5.3 |

The highest of the five medians was up to 8 in 100 above the lowest
for the first three cases here and up to 64 in 100 for the other
three, and up to 25 in 100 for Go.

`held/table` is the memory that the answer for 100,000 constants
holds: 38.9 MB here, measured as the growth of the process, against
69.8 MB of live heap for Go. A heap profile says 387 bytes for each
constant: the rows of `FileInfo`, the values of the constant
expressions, and the objects and names of the store.

What bounds a check is the arithmetic of the constants, which is
`goconstant`: in `check/table` a quarter of the constants divide a
float or multiply complex numbers. `check/small` is mostly the 2.3
microseconds of a new store. `check/joined` joins 10,000 strings in
one expression, which Go checks in quadratic time. `check/forward` is
2,000 constants that each refer to the next: 4,000 levels, so two
threads are started for fresh stacks.

`under`, `unalias` and `all_basic` of `gotypes` got a short way for
basic types in this crate's first change, measured here: 263 million
instructions for 20,000 constants of the table before and 219 million
after.

## Deliberate breaks

901 one-line breaks of the sources were run against the tests of the
crate on 2026-12-09: 610 fail a test (8 of them by never ending), 233
do not compile, and 58 pass. The first round had 170 that passed.
They were closed with 46 more packages written by hand, by leaving
out what cannot be reached yet (`src/CLAUDE.md` lists it), and with
the tests in `src/tests/words.rs`. The breaks that still passed were
then run against 300,000 recorded packages, which caught six more
that have a package by hand now.

The 58 change nothing that can be observed:

- 12 are speed or memory alone: whether a refusal comes with its
  cause where nobody reads it (3), the sizes and the step of the fresh
  stacks (4), what `seal` lets go (2), a capacity and the start value
  of a buffer (2), and the way out of `init_order` when no constant
  refers to another.
- 11 are the answer for what cannot be missing: an `unwrap_or`, a
  `map_or`, an `is_some_and` or a `let else` on an id that is always
  good.
- 8 are words of `composite_kind` for kinds of types that cannot be
  made yet.
- 4 drop a `return` after which nothing more is reported: after an
  operand is made invalid in `assignment`, in `match_types` and for
  `~` (the next error would name an invalid operand, which Go drops),
  and after `constant result is not representable`.
- 2 drop Go's reset of the operand in `expr_internal`: every caller
  hands in an invalid one, whose type nothing reads.
- 5 are flags of a row of `FileInfo` that are read only while the row
  is pending, and `last` where the type given is typed or is the
  untyped nil that stays.
- 2 are the `constraint` flag of `unmet` in `assignable_to`: nothing
  converts to `comparable` or compares against it one way only.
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
