# crates/gotypes

The types, objects, scopes and packages of Go programs and the universe
they start from: the data of Go's `go/types`, at Go 1.27, without the
checker. The type checker fills a store with them, and hover, completion
and the diagnostics print them, so the texts are held to Go's own.

- `Cargo.toml` inherits everything from the workspace. `goconstant` is
  the values of constants, `gosyntax` the positions, the quoting and
  the test for an exported name, and `gounicode` the comparison of two
  names without their case. `recorded` is for the tests and
  `stopwatch` for the benchmark.
- `src/` holds the code. Its `CLAUDE.md` has the design, what differs
  from Go and what is not here yet.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records what `go/types`
  answers for small programs it makes up: `main.go` writes the records,
  `types.go` runs a program of types and says what is recorded of the
  result, `scopes.go` does the same for scopes, `sets.go` says what is
  recorded of a type set, the predicates and two types that are
  compared, `sizes.go` what is recorded of the size of a type and makes
  the programs for it, `members.go` what is recorded of the fields
  and methods of a type and makes the programs for them, `programs.go`
  makes the programs, the ones written by hand first, and `pairs.go`
  makes those of two types and of type sets. It is its own Go module.
  Nothing in the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program and `members.go` its cases of fields and
  methods. It is its own Go module.

## Checking against Go

Of Go's own tests only `TestIsAlias` runs without the checker. It is
ported in `src/tests/alias.rs`. The gate compares with Go's recorded
answers for 7,939 observations, in `src/tests/recorded.tsv` and
`src/tests/members.tsv`, without needing Go. After a change, compare
on a large recorded file too:

```sh
cd crates/gotypes/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -n 300000 > /tmp/gotypes.tsv
GOTYPES_FIXTURES=/tmp/gotypes.tsv cargo test --release -p gotypes recorded
```

That takes Go ten seconds and the comparison four. `-seed` picks other
programs, and `-run "same basic:2 basic:3"` prints Go's answer for one
record. After changing the recorder, record the gate's files again,
which are the two parts of one run:

```sh
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate types > ../../src/tests/recorded.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate members > ../../src/tests/members.tsv
```

The flag lets `sets.go` and `members.go` reach by `//go:linkname` the
predicates, the type set and the checker's `missingMethod`, which
`go/types` does not export.

On 2026-12-08 all 562,801 answers of the command above agreed. The first
comparison of the gate's file had 92 of 3,384 that differed, and the
large file found more. They were six mistakes: the text of `byte` as an
object, a package note that Go's default writer does not write, a type
parameter bound twice, positions that were off by one, a fixed program
that declared a name in Go's own universe, and the constraint of a type
parameter over an invalid type.

Type sets, identity and the predicates came later the same day: all
545,333 answers agree for seeds 1 and 2. The first comparison had 12 of
37,514 that differed and the next 18 of 545,299. They were four
mistakes here and one in the recorder: Go panics for a struct field
without a type and for a type parameter without a constraint, Go's sort
of methods panics for an unexported method without a package beside
one with a package, and the set of `comparable` was computed again as
every type when it was read under a substitution.

Sizes came next: all 1,431,817 answers agree for seeds 1 and 2, and
341,144 of them are sizes, alignments and offsets. They agreed at the
first comparison. A program of sizes gets its own random numbers, so
the other programs of a seed are the ones they were. Besides the
random programs every recording has each pair of 22 types of different
sizes as fields around each other and as the element of an array, and
86 programs written by hand for arrays and structs that are too large
and for what Go panics on.

The lookup of fields and methods, method sets and missing methods
came after that: all 2,032,081 answers agree for seeds 1 and 2, and
600,264 of them are lookups, method sets and missing methods. The
first comparison had one that differed: `MissingMethod` does not look
at the type when the interface has no methods. A program of members
gets its own random numbers too. Every recording also has 22 types
written by hand, 16 pairs of a type and an interface for each reason
that a method is missing, and seven programs that are too long to
write: a field behind seven embedded structs, a walk through five
defined types that ends in two which embed each other, a type with 40
methods, and two types embedded side by side that share 39, 29, 30 and
31 methods.

The recorder leaves out a `set` and a `size` of something that is no
type, and a `same` where Go panics inside its substitution, which is
not here.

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
| `held/declare` | 11,010,048 | 14,847,680 | 1.3 |
| `held/signature` | 28,532,736 | 53,602,056 | 1.9 |
| `store/new` | 2,644 | | |
| `declare/1000` | 46,094 | 134,535 | 2.9 |
| `types/make` | 7,575 | 69,807 | 9.2 |
| `signature/make` | 67,042 | 261,096 | 3.9 |
| `struct/make` | 130,503 | 880,525 | 6.7 |
| `named/make` | 162,672 | 453,014 | 2.8 |
| `lookup/hit` | 8,450 | 8,755 | 1.0 |
| `lookup/miss` | 3,310 | 8,508 | 2.6 |
| `lookup/parent` | 13,869 | 33,441 | 2.4 |
| `text/basic` | 13 | 219 | 16.8 |
| `text/map` | 153 | 450 | 2.9 |
| `text/signature` | 192 | 481 | 2.5 |
| `text/struct` | 249 | 765 | 3.1 |
| `text/interface` | 174 | 316 | 1.8 |
| `text/named` | 47 | 256 | 5.4 |
| `text/deep` | 33,933 | 109,867 | 3.2 |
| `object/var` | 28 | 298 | 10.6 |
| `object/func` | 246 | 496 | 2.0 |
| `object/type` | 35 | 309 | 8.8 |
| `same/struct` | 56 | 106 | 1.9 |
| `same/signature` | 20 | 35 | 1.8 |
| `same/interface` | 37 | 344 | 9.3 |
| `same/generic` | 222 | 839 | 3.8 |
| `same/deep` | 2,111 | 5,496 | 2.6 |
| `comparable/struct` | 41 | 118 | 2.9 |
| `sets/compute` | 647,035 | 1,550,855 | 2.4 |
| `size/struct` | 48 | 332 | 6.9 |
| `size/mixed` | 50 | 280 | 5.6 |
| `size/nested` | 205 | 6,034 | 29.4 |
| `size/defined` | 227 | 6,028 | 26.6 |
| `size/align` | 204 | 332 | 1.6 |
| `size/offsets` | 184 | 3,067 | 16.7 |
| `member/field` | 41 | 62 | 1.5 |
| `member/method` | 35 | 51 | 1.5 |
| `member/embedded` | 132 | 602 | 4.6 |
| `member/promoted` | 110 | 532 | 4.8 |
| `member/miss` | 112 | 511 | 4.6 |
| `mset/named` | 119 | 1,484 | 12.5 |
| `mset/embedded` | 295 | 4,457 | 15.1 |
| `missing/none` | 127 | 289 | 2.3 |
| `missing/promoted` | 499 | 2,932 | 5.9 |
| `missing/all` | 88 | 111 | 1.3 |

The `same` cases compare two types that were made the same way and are
identical: a struct of eight fields, `func(a int, b string) (bool,
error)`, an
interface of five methods, `func[S ~[]E, E any](s S) E`, and a pointer
1,000 deep. `comparable/struct` asks whether the struct is comparable,
and `sets/compute` makes 1,000 interfaces of five methods, `error` and
`~int | ~string` and computes the type set of each. Both programs
print 1 for an answer of true.

The `size` cases ask the gc compiler on amd64 for the size of a struct
of eight `int`, of one with eight fields of different sizes, and of
that one four deep in its last field, without and with a defined type
at each level. `size/align` asks for the alignment of the deep one and
`size/offsets` for the offsets of its fields. Both programs print the
answer. Their rows are from the run for sizes, in which the cases
above were measured again against a build of the commit before and
none moved.

The `member` cases look up the last of eight fields of a struct, the
last of five methods of a defined type, that field and that method
through three embedded fields, and a name that is not there. `mset`
is the method set of the type with five methods and of the one that
gets them through three embedded fields. `missing` asks which of the
five methods of an interface a type lacks: the type that has them,
the one that gets them through the embedded fields, and a struct
without methods. The lookups print how many indices lead to what was
found, the method sets how many methods they have, and `missing` 1
where a method is missing. Their rows are from the run for them, in
which the cases above were measured again against a build of the
commit before.

What bounds them: a lookup in the type itself is the search for the
`Name` of the text and one comparison of two numbers for each field or
method, about 1,100 instructions, and nothing is allocated. Go compares
texts, so the two are close. Behind embedded fields this allocates one
`Vec` for the walk, and Go a list of indices and a map for each depth.
A method set took 320 ns at first: a profile showed the sort comparing
ids byte by byte through three chained iterators, and three vectors
that grew. `by_id` now compares the names alone where the paths are
one, and the table starts with room for 16 ids. `missing/promoted` is
five lookups through the embedded fields, here and in Go.

A lookup once took 10 ns more for the same instructions: the type at
a place of the walk had become 8 bytes and was returned by value, so
it was read as one word right after its three fields were written one
by one, which the processor has to wait for. `Walk::get` returns a
reference and the callers read the fields they need.

The older cases moved by up to 6 in 100 either way in that run, which
this machine does between two runs of one program. Two were looked at
closer. `comparable/struct` read between 38 and 52 ns from one build
to the next against 41, with 1,152 instructions for a call against
1,158 before and the same time in a program that does nothing else.
`text/deep` is 5 in 100 slower: a type nested deeper than 32 now keeps
the place of each type it is inside, 2 in 100 instructions more, and
no type of a real program is that deep.

What bounds the sizes: here a field costs 6 ns, which is reading its
object, its type and adding up, and a type is measured once. Go
measures the last field of a struct twice for its size and the gc
compiler all fields again for the alignment, so its time doubles with
each level: the deep struct takes it 22 times as long as the flat one,
and 4 times here. `size/align` is the closest because the walk here
finds the size with the alignment, which Go does not need for it.

What bounds the others: a comparison follows one id to the next and reads 16
bytes for each type, where Go follows pointers and switches on the
dynamic type. `same/interface` reads a kept type set here and in Go,
and Go then compares the ids of the methods as texts. `same/generic`
is the price of the environment: Go allocates the substituted types,
this reads each type through a frame. In `sets/compute` most of the
time is making the methods and sorting them, in both.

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

The run for identity found `same/signature` at 50 ns, slower than
Go: every pair of parameters called the comparer, which then found the
two ids equal. The ids are compared before the call now. It also
showed `struct/make` a fifth slower than before, after the search for
two fields of one id had become the one that type sets use. That is
why a name now keeps whether it is exported. For it, `store/new` and
`declare/1000` cost a sixth more than in the table before.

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
  how much room is set aside: `FEW` and `dotted`, which were in
  `src/construct.rs` then and which `Ids` in `src/ids.rs` replaced,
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

For type sets, identity and the predicates, 663 one-line breaks of the
ten files of `src/` that were added or changed (compare, terms,
typeset, predicates, identical, under, ids, nesting, construct and
names) were run the same day: 339 fail a test, 8 of them by running out of time, 302 do
not compile, and 22 pass. The 22 change no answer:

- 13 decide which of two equal ways is taken or how full a table gets:
  `SHORT`, the fill of the table of names, the slow way for names with
  a dot taken always, the second half of the test for two interfaces
  that were met the other way round (without it the comparison goes
  once more around), the numbers that tell lists of new type parameters
  apart, and which of two equal kinds `max_type` returns.
- 5 make the hash of `Mix` or the walk through the table of names
  worse, but not wrong.
- 1 is about four billion frames in one comparison.
- 3 are a branch that no id of this store reaches.

The first run had 49 of 577 that passed. Code they showed to be
unneeded is gone: dropping frames after a comparison, a second
implementation of `under` and `unalias`, an early return in
`intersect`, a count of terms, a shortcut for one object compared with
itself, and passing on that a kept type set is broken. 16 programs
for the recorder and 11 unit tests were added.

For sizes, 320 one-line breaks of `src/sizes.rs` were run the same
day: 250 fail a test, 29 do not compile, and 41 pass. The 41 change no
answer:

- 39 make the largest alignment of an architecture 9 where it is 8.
  Nothing is aligned to more than 8 bytes, so only a smaller number
  shows.
- 1 is the number that marks a struct as too large for its next field:
  any negative number does.
- 1 lets an element of an array be 0 bytes after rounding, which it is
  not at that place.

The first run had 52 of 329 that passed. What they showed to be
unneeded is gone: an alignment of 1 for a type without a size, which
only arrays and structs can be and those are not aligned by their
size, and a way of its own for the empty struct.

For the lookup of fields and methods, 336 one-line breaks of the eight
files of `src/` that were added or changed (lookup, embedded, path,
selection, missing, methodset, nesting and ids) were run the same
day: 140 fail a test, 5 of them by running out of time, 178 do not
compile, and 18 pass. The 18 change no answer:

- 9 decide which of two equal ways is taken or how much room is set
  aside: how many defined types a walk keeps without memory of its
  own, `SHORT` in `src/nesting.rs` and in `src/path.rs`, `ROOM` in
  `src/methodset.rs`, and the slow way for names with a dot taken
  always.
- 2 change what a `Path` holds before it is filled.
- 5 are a branch that no id of this store reaches: an object without
  an entry.
- 2 are about what cannot be told apart: whether an embedded field
  without a type counts as a pointer, for which Go panics when it
  looks at the field, and whether a defined pointer type is looked up
  as a value with an address, which changes nothing behind a pointer.

The first run had 35 of 358 that passed. What they showed to be
unneeded is gone: the depths that the table of a method set kept for
each id, the place and the index of a field that the start of a walk
carried, and a second result of `Ids::place`. `lookup_selection` now
asks `lookup_field_or_method`, and a missing method of an interface is
found by the search that the lookup has. 9 programs for the recorder
and 3 unit tests were added, the program with the deep field got
indices that are not all 0, and the recorder now records the panic for
a missing method that is asked of what is no interface.
