# crates/gotypes

The types, objects, scopes and packages of Go programs and the universe
they start from: the data of Go's `go/types`, at Go 1.27, without the
checker. The type checker fills a store with them, and hover, completion
and the diagnostics print them, so the texts are held to Go's own.

- `Cargo.toml` inherits everything from the workspace. `goconstant` is
  the values of constants and `gosyntax` the positions, the quoting and
  the test for an exported name. `recorded` is for the tests and
  `stopwatch` for the benchmark.
- `src/` holds the code. Its `CLAUDE.md` has the design, what differs
  from Go and what is not here yet.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records what `go/types`
  answers for small programs it makes up: `main.go` writes the records,
  `types.go` runs a program of types and says what is recorded of the
  result, `scopes.go` does the same for scopes, and `programs.go` makes
  the programs, the ones written by hand first. It is its own Go
  module. Nothing in the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

Of Go's own tests only `TestIsAlias` runs without the checker. It is
ported in `src/tests/alias.rs`. The gate compares with Go's recorded
answers for 3,434 observations, in `src/tests/recorded.tsv`, without
needing Go. After a change, compare on a large recorded file too:

```sh
cd crates/gotypes/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . -n 300000 > /tmp/gotypes.tsv
GOTYPES_FIXTURES=/tmp/gotypes.tsv cargo test --release -p gotypes recorded
```

That takes Go five seconds and the comparison as long. `-seed`
picks other programs. After changing the recorder, record the gate's
file again:

```sh
GOTOOLCHAIN=go1.27.0 go run . -gate > ../../src/tests/recorded.tsv
```

On 2026-12-08 all 562,801 answers of the command above agreed. The first
comparison of the gate's file had 92 of 3,384 that differed, and the
large file found more. They were six mistakes: the text of `byte` as an
object, a package note that Go's default writer does not write, a type
parameter bound twice, positions that were off by one, a fixed program
that declared a name in Go's own universe, and the constraint of a type
parameter over an invalid type.

The recorder leaves out a record where Go panics while it computes a
type set, about 300 of the large file: type sets are not ported.

## Benchmark

```sh
cargo run --release -p gotypes --example bench > /tmp/rust.tsv
(cd crates/gotypes/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`crates/stopwatch/CLAUDE.md` says how to read the lines. Both programs
must print the same work.

Lowest medians of three runs each on 2026-12-08, in nanoseconds, on a
shared machine where numbers moved by up to a half between runs. The
cases that make something make 1,000 of it, and the lookups look 1,000
names up. The two `held` lines are bytes.

| case | Rust | Go 1.27 | Go / Rust |
| --- | ---: | ---: | ---: |
| `held/declare` | 11,014,144 | 14,847,680 | 1.3 |
| `held/signature` | 28,524,544 | 53,607,376 | 1.9 |
| `store/new` | 2,254 | | |
| `declare/1000` | 40,768 | 128,906 | 3.2 |
| `types/make` | 7,068 | 64,283 | 9.1 |
| `signature/make` | 63,591 | 217,303 | 3.4 |
| `struct/make` | 133,040 | 864,196 | 6.5 |
| `named/make` | 152,107 | 439,747 | 2.9 |
| `lookup/hit` | 8,206 | 8,714 | 1.1 |
| `lookup/miss` | 2,923 | 8,438 | 2.9 |
| `lookup/parent` | 13,311 | 32,997 | 2.5 |
| `text/basic` | 13 | 193 | 14.8 |
| `text/map` | 134 | 433 | 3.2 |
| `text/signature` | 165 | 438 | 2.7 |
| `text/struct` | 239 | 708 | 3.0 |
| `text/interface` | 166 | 288 | 1.7 |
| `text/named` | 49 | 236 | 4.8 |
| `text/deep` | 33,501 | 113,297 | 3.4 |
| `object/var` | 29 | 288 | 9.9 |
| `object/func` | 220 | 455 | 2.1 |
| `object/type` | 33 | 295 | 8.9 |

`lookup/hit` is level with Go: the three runs here were between 8,206
and 12,500. One lookup hashes the text of the name, compares it with the
name in the table and then finds the object by two numbers. Go hashes
the text with the processor's AES instructions and finds the object in
one table. Through nested scopes (`lookup/parent`) the text is hashed
once here and once for each scope in Go.

The `held` lines are not measured the same way. Rust's is the growth of
the memory the process holds, which counts what the allocator keeps
besides. Go's is the heap in use after a collection, and its names are
made before and not counted. Both favour Go.

The first run of the benchmark found two things no test had seen: a
table of names whose hash put similar names in the same places
(`declare/1000` took 906,573 ns and `lookup/hit` 319,655), and a set of
allocated texts in `new_struct` (`struct/make` took 978,396).
`src/CLAUDE.md` says what replaced them.

## Deliberate breaks

939 one-line breaks of the sources were run against the tests of the
crate on 2026-12-08: 523 fail a test, 6 of them by running out of time
or memory, 383 do not compile, and 33 pass. The 33 change nothing that
a test can observe:

- 16 move a bound that only decides which of two equal ways is taken or
  how much room is set aside: `FEW` and `dotted` in `src/construct.rs`,
  the fill of the table of names, `SHORT` in `src/nesting.rs`, `STEPS`
  and `ROOM` in `src/typestring.rs`.
- 5 make the hash of `Mix` or the walk through the table of names
  worse, but not wrong.
- 9 are about a store that is full, which takes four billion scopes,
  objects or names.
- 3 are a branch that no id of this store reaches: an object without an
  entry in `visible`, the start of the empty list, and whether the
  universe is listed as a child of no scope.

The first run had 121 of 970 that passed. Three fields that nothing
read are gone (`from_rhs` of a defined type, `complete` of an
interface, the optional `actual` of an alias), 50 records and 17 unit
tests were added, and the recorder now observes the scope an object is
declared in, the value of a constant and the package of a package
name.
