# crates/gotypes

The types, objects, scopes and packages of Go programs and the universe
they start from: the data of Go's `go/types`, at Go 1.27, without the
checker. The type checker fills a store with them, and hover, completion
and the diagnostics print them, so the texts are held to Go's own.

- `Cargo.toml` inherits everything from the workspace. `goconstant` is
  the values of constants, `gosyntax` the positions, the quoting,
  the test for an exported name and the tree of an expression, and
  `gounicode` the comparison of two names without their case and the
  text of bytes that are no UTF-8. `recorded` is for the tests and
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
  and methods of a type and makes the programs for them,
  `generics.go` what is recorded of an instance and makes the programs
  for them, `methods.go` what is recorded of the methods of a defined
  type and makes the programs of generic types with methods,
  `implements.go` what is recorded of a type and an interface it may
  implement, of the underlying type a type set shares and of an
  instance that is validated, and makes the constraints for them,
  `unify.go` what a unifier says of pairs of types and makes the
  programs for it, `infer.go` what the checker infers for a call and
  makes the calls, `exprs.go` the text of an expression and makes
  the sources for it, `programs.go` makes the programs, the ones
  written by hand first, and `pairs.go` makes those of two types and
  of type sets. It is its own Go module. Nothing in the gate builds
  it.
- `tools/gobench/` is the benchmark again, for Go's `go/types`:
  `main.go` is the program, `members.go` its cases of fields and
  methods, `generics.go` its cases of instances, `methods.go` its
  cases of the methods of instances, `implementing.go` its cases
  of what implements what, `unifying.go` its cases of unification,
  `inferring.go` its cases of inference, which reach the
  checker's `infer` by `//go:linkname`, and `exprs.go` its cases of
  the text of an expression. It is its own Go module.

## Checking against Go

Of Go's own tests `TestIsAlias` and `TestExprString` run without the
checker. They are ported in `src/tests/alias.rs` and
`src/tests/exprs.rs`. The gate compares with Go's recorded answers
for 21,644 observations, in `src/tests/recorded.tsv`,
`src/tests/members.tsv`, `src/tests/generics.tsv`,
`src/tests/methods.tsv`, `src/tests/implements.tsv`,
`src/tests/unify.tsv`, `src/tests/infer.tsv` and
`src/tests/exprs.tsv`, without needing Go. After a change, compare
on a large recorded file too:

```sh
cd crates/gotypes/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -n 300000 > /tmp/gotypes.tsv
GOTYPES_FIXTURES=/tmp/gotypes.tsv cargo test --release -p gotypes recorded
```

That takes Go two minutes and the comparison a minute and a half. `-seed`
picks other programs, and `-run "same basic:2 basic:3"` prints Go's
answer for one record, with what Go panicked for on standard error
when `GOFIXTURES_WHY` is set. After changing the recorder, record the
gate's files again, which are the eight parts of one run:

```sh
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate types > ../../src/tests/recorded.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate members > ../../src/tests/members.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate generics > ../../src/tests/generics.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate methods > ../../src/tests/methods.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate implements > ../../src/tests/implements.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate unify > ../../src/tests/unify.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate infer > ../../src/tests/infer.tsv
GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . -gate exprs > ../../src/tests/exprs.tsv
```

`generics.tsv` has the first 960 of the 1,500 random programs of
instances that a gate run makes, `methods.tsv` the programs of
methods of its first 720 rounds, of which every fourth makes them,
`implements.tsv` the records of `implements.go` of its first 220
rounds, `unify.tsv` the programs of unification written by hand
and the random ones of all 1,500 rounds, of which every second makes
one, `infer.tsv` the calls written by hand and one random call
of each of the 1,500 rounds, and `exprs.tsv` the sources written by
hand and one random source of each round. That keeps each under the
megabyte that a file read into a test may have.

The flag lets `sets.go`, `members.go`, `implements.go`, `unify.go`
and `infer.go` reach by `//go:linkname` the predicates, the type
set, the checker's `missingMethod`, `implements` and `assertableTo`,
`commonUnder` with the text of its error, the unifier (`newUnifier`,
`unify`, `unknowns`) and the checker's `infer`, which `go/types`
does not export. `types.go` reaches
`setType` of an object the same way, for the word that gives a
variable its type after the interface around it was made.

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

Instances and the substitution that makes them came on 2026-12-09:
all 2,933,175 answers agree for seeds 1 and 2, and 225,310 of them are
what an instance is made of. A program of instances gets its own
random numbers, and is recorded as `text`, `more`, `set` and `size`
too, and two of them as `same`. Every recording also has 79 programs
and 77 pairs written by hand. What the comparison found were Go's
rules more than mistakes: Go never counts the type arguments of a
defined type, a context tells two generic types of one text apart,
mutual types of one package come back to one type and of two packages
do not, and Go asserts while it hashes that no generic function type
is inside another. `src/CLAUDE.md` lists them. The last one that
differed was in the recorder: Go panics when it compares two generic
function types inside the type arguments of two instances, which is
left out as it is outside instances.

The methods of instances came later that day, with the lookup, the
method sets and the missing methods through them: all 3,921,809
answers agree for seeds 1 and 2. 88,474 of them are the methods of a
generic type or an instance as `Named.Method` makes them, and 900,160
are lookups, method sets and missing methods of generic types with
methods, their instances and structs that embed those. A program of
methods gets its own random numbers. Every recording also has 26
types written by hand, 8 structs that embed instances and 12 pairs of
a type and an interface. The gate's file agreed but for 2 of 1,256
at the first comparison: Go panics for the text of a selection whose
method has no receiver, so `selection_string` is an `Option` now.
The large file then had 81 of 1,960,855 that differed, and 1 for the
second seed. Both were the recorder's: it asked a second question of
an interface that Go had left half made when it panicked for the
first, and it cut the name of a method with type parameters of its
own at the wrong place. The recorder now runs a program again before
the question that follows a panic.

What implements what came on 2026-12-09 too, with the underlying
type that a type set shares and the instances that are validated:
all 7,955,943 answers agree for seeds 1 and 2, and 4,034,134 of them
are of the five new kinds. Every program of members and of methods
is also asked whether its type implements its interface, every
program of instances is made again with validation, and every second
round makes a constraint of its own (methods, terms, `comparable`,
embedded interfaces) with a type to hold against it and a generic
type to instantiate. Every recording also has 119 pairs, 35 type
parameters and 32 instantiations written by hand. The gate's file
agreed but for 3 of 3,098 at the first comparison, which were the
test's own: Go's API asks a type parameter without a constraint for
its interface and panics. The two large files agreed at once.

Unification came on 2026-12-09 as well: all 8,933,291 answers agree
for seeds 1 and 2, and 977,348 of them are unifications. A record
holds a whole unifier: the type parameters it binds, the types some
of them start with, whether interfaces are inferred from, and one
pair of types after the other, each in its mode. Go's answer is yes
or no for each pair and then what each type parameter stands for,
which of them share a type, and how many have none. A random program
makes a type with up to three type parameters in it and writes it a
second time with types in their place and a change here and there
(another type, a name over it, an alias, another direction of a
channel). Every pair of types that is recorded as `same`, and every
pair of a type and an interface, is also unified without type
parameters in three ways: loosely with and without inferring from
interfaces, and exactly. Every recording also has 310 programs
written by hand, among them interfaces inside themselves and inside
each other, types 50 and 51 deep, and 60 pairs side by side. The
gate's file agreed at the first comparison. To see that the
comparison can fail, the depth at which Go panics was set to 49,
and one record differed.

Inference came last on 2026-12-09: all 9,533,409 answers agree for
seeds 1 and 2, and 600,118 of them are inferences. A record is a
call: the type parameters, the type arguments that are given, and a
parameter with its argument as often as the call has them. Go's
answer is the type arguments, or the text of its error. A random
call has one to three type parameters, two in five of them with a
constraint of 16 kinds (one type, a type with a tilde, a union,
methods, an earlier type parameter, a type with another type
parameter inside), a parameter for most of them, typed and untyped
arguments that mostly fit, a type argument one time in four, and now
and then a generic function for an argument. Of 100 answers 48 are
type arguments, 22 that a type parameter cannot be inferred, 13 that
a type does not satisfy its constraint, 6 none for an invalid
argument, and the rest mismatches and panics. Every recording also
has 189 calls written by hand. The gate's file and both large files
agreed at the first comparison. To see that the comparison can fail,
one word of an error was changed, and 555 of 1,661 records differed.
The first random calls taught more about Go than about this crate:
an interface inside itself and a type parameter that is its own
constraint overflow Go's stack, which no recorder survives, so the
programs avoid both, and one type parameter cannot be the type
parameter of two generic function arguments.

The text of an expression came after inference on 2026-12-09, the
first piece of the checker: all 10,134,460 answers agree for seeds 1
and 2, and 601,048 of them are expressions. A record is a source.
Go parses it as an expression, errors or not, and the answer is the
text of what the parser gives and of every expression inside it, so
one record asks about each name, argument, field and statement of a
function literal too. A random source is made up from a grammar of
every kind of expression and type, four deep at most, or taken from
the standard library, which has 1,008,638 different expressions of
160 bytes or less that are neither a name nor a literal, and every
second source then has bytes cut out, put in or said twice. The gate
has none from the standard library, which takes seconds to read.
Every recording also has 524 sources written by hand, the 78 of
Go's own test among them. The gate's file and both large files
agreed at the first comparison. To see that the comparison can
fail, the word `literal` got another bracket in Go's answers, and 24
of 2,016 records differed. No source of a record is as deep as the
writer calls itself, so the test writes every text also with its
list of waiting pieces from the depths 0 to 3.

The recorder leaves out an `infer` whose answer changes from run to
run, a `set` and a `size` of something that is no
type, an `impl`, `sat` or `assert` where one of the two is no type,
and a `same`, an `inst` or a `valid` where Go panics while it
compares two generic function types of which one has a type
parameter without a constraint.

## Benchmark

```sh
cargo run --release -p gotypes --example bench > /tmp/rust.tsv
(cd crates/gotypes/tools/gobench && GOTOOLCHAIN=go1.27.0 go run -ldflags=-checklinkname=0 . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`crates/stopwatch/CLAUDE.md` says how to read the lines. Both programs
must print the same work. The flag lets the Go program reach
`commonUnder`, which `go/types` does not export.

Lowest medians of three runs each on 2026-12-08, in nanoseconds, on a
shared machine where numbers moved by up to a half between runs. The
cases that make something make 1,000 of it, and the lookups look 1,000
names up. The three `held` lines are bytes.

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
| `same/interface` | 22 | 324 | 14.7 |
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
| `held/instance` | 67,182,592 | 103,904,104 | 1.5 |
| `inst/make` | 361,106 | 3,730,924 | 10.3 |
| `inst/func` | 244,395 | 2,475,370 | 10.1 |
| `inst/found` | 35 | 516 | 14.7 |
| `inst/identical` | 9 | 18 | 2.0 |
| `inst/text` | 61 | 302 | 5.0 |
| `inst/methods` | 1,044,656 | 8,240,970 | 7.9 |
| `inst/select` | 63 | 80 | 1.3 |
| `inst/mset` | 228 | 2,699 | 11.8 |
| `inst/missing` | 238 | 357 | 1.5 |
| `impl/methods` | 232 | 561 | 2.4 |
| `impl/lacks` | 326 | 729 | 2.2 |
| `impl/terms` | 139 | 252 | 1.8 |
| `impl/comparable` | 97 | 221 | 2.3 |
| `assert/to` | 225 | 563 | 2.5 |
| `core/union` | 28 | 27 | 1.0 |
| `valid/make` | 237,729 | 1,743,102 | 7.3 |
| `unify/slice` | 40 | 201 | 5.0 |
| `unify/func` | 68 | 329 | 4.8 |
| `unify/struct` | 89 | 380 | 4.3 |
| `unify/named` | 50 | 216 | 4.3 |
| `unify/under` | 50 | 212 | 4.2 |
| `unify/methods` | 299 | 971 | 3.2 |
| `unify/core` | 78 | 271 | 3.5 |
| `infer/slice` | 170 | 998 | 5.9 |
| `infer/two` | 246 | 1,407 | 5.7 |
| `infer/core` | 440 | 2,007 | 4.6 |
| `infer/untyped` | 142 | 1,051 | 7.4 |
| `infer/given` | 195 | 1,345 | 6.9 |
| `infer/methods` | 241 | 1,806 | 7.5 |
| `infer/fails` | 283 | 1,245 | 4.4 |
| `expr/name` | 19 | 47 | 2.5 |
| `expr/call` | 95 | 155 | 1.6 |
| `expr/literal` | 91 | 156 | 1.7 |
| `expr/type` | 94 | 155 | 1.6 |
| `expr/deep` | 13,187 | 6,416 | 0.5 |
| `expr/chain` | 29,662 | 19,275 | 0.6 |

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

The `inst` cases use `G[P any]`, a struct of a `P`, a `[]P`, a
`map[string]P`, a `*G[P]` and four `int`, and
`func[P any](a P, b []P) P`. `inst/make` makes 1,000 instances of `G`
in one context, each with an array type of its own length for an
argument, and asks each for its underlying type. `inst/func` does that
with the function type. `inst/found` asks the context for an instance
it has, `inst/identical` compares two instances of `G[int]` from two
contexts, and `inst/text` writes one. `held/instance` is the memory of
100,000 instances made as in `inst/make`. Both programs print how many
they made, 1 for found and identical, and the length of the text.
Their rows are from the run for instances on 2026-12-09.

The last four rows give `G` three methods, each declared as the
checker declares it, with a type parameter `R` of its own and the
receiver `G[R]` or `*G[R]`: `Get() R`, `Set(x R)` of the pointer and
`Len() int`. `inst/methods` makes 1,000 instances as `inst/make` does
and asks each for its three methods. The other three ask `*G[int]`,
whose methods are made: `inst/select` looks up `Set`, `inst/mset` is
its method set, and `inst/missing` asks which method of an interface
of the three it lacks. Both programs print the 3,000 methods, the one
index, the three methods of the set, and 0. Their rows are lowest
medians of five runs on 2026-12-09, when the machine was slower than
for the rows above: `inst/make` read 538,747 and 5,082,585 in the same
runs, and `member/method` 53 and 91.

The last seven rows ask what an assignment to an interface, a type
assertion and a checked instantiation ask. `impl/methods` asks
whether the defined type with five methods implements the interface
of the five, and `impl/lacks` an interface of six. `impl/terms` asks
whether a defined type over `float64` satisfies
`~int | ~string | ~float64`, and `impl/comparable` whether the struct
of eight `int` satisfies `comparable`. `assert/to` asks whether a
value of the interface of five can have the defined type.
`core/union` asks for the underlying type that `~[]int | S` shares,
where `S` is defined over `[]int`. `valid/make` makes 1,000 instances
of `H[P comparable]`, a struct of a `P` and seven `int`, each with an
array type of its own, and checks the argument, without asking for
the underlying type. Both programs print 1 for yes and the 1,000
instances. Their rows are lowest medians of five runs on 2026-12-09,
when the machine was slower again: `inst/make` read 525,582 and
5,481,652 in the same runs, `member/method` 49 and 95, and
`missing/none` 182 and 502.

The `unify` rows are what the inference of type arguments asks for
one argument of a call. Each makes a unifier for the type parameters
`P` and `Q` and unifies one pair as in an assignment: `[]P` with
`[]int`, `func(a P, b []Q)` with `func(a int, b []string)`, a struct
of a `P` and seven `int` with one of eight `int`, `G[P]` with
`G[int]`, `[]P` with a defined type over `[]int`, the interface of
five methods with the defined type that has them, where interfaces
are inferred from, and a type parameter over `~[]int | S` with
`[]P`. Both programs print 1 for yes. Their rows are lowest medians
of five runs on 2026-12-09, when the machine was faster than for the
rows above: `inst/make` read 350,796 and 3,446,772 in the same runs,
`member/method` 34 and 50, and `missing/none` 128 and 282. The five
runs of `unify/slice` read 40 each here and 201 to 210 in Go.

What bounds them: `unify/slice` runs 756 instructions, of which 229
make the unifier and drop it, which is one allocation for the list
of type parameters. Go makes a map and a cell for each type
parameter. `unify/methods` runs 4,285 instructions: the five
lookups of `missing/none` and five function types held against each
other. Go's side was not profiled.

In those runs the older cases were measured against a build of the
commit before. They read between 0.86 and 1.05 of it, but for
`same/interface` at 0.69: 22 ns against 32, and 324 in Go. Two
interfaces compared run 628 instructions against 900. The unifier
compares the ids of methods in two more places, so `same_id` was no
longer put into the comparison of two interfaces, which had been its
one caller, and that cost 43 instructions. `same_id` now answers for
one name of one package, or one exported name, in a few
instructions that go into every caller, and asks the rest in a
function of its own. The lookup lost 13 and 21 instructions the same
way, when the unifier became the second caller of `member`: the
branch for a defined pointer type is a function of its own now, and
`member/field` and `member/method` run 882 and 810 instructions
against 883 and 811. Two instances compared run 266 against 272. A
first version asked for what each of the two was made from a second
time and read 13 ns for `inst/identical` against 9. The kinds of
type that are made of element types alone are one function for the
comparison and the unifier, `of_elements`. With it two structs run
1,122 instructions against 1,114 and a pointer 1,000 deep 54,101
against 53,098, one more for each level. `comparable`,
`missing/none` and a method set run the same as before.

The benchmark showed one thing about itself: with the function type
of `signature/make` made by a function that the cases of `unify`
shared, the case read 84,000 ns against 62,000, though the crate
made it the same way. The case has its own code again and
`unify/func` a smaller type.

The `infer` rows are one call of a generic function each, as the
checker hands it to its inference: `F[P any]([]P)` with a slice of
`int`, `F[P, Q any](P, []Q)` with an `int` and a slice of `string`,
`F[S ~[]E, E any](S)` with a slice of `int`, where the constraint
gives `E`, `F[P any](P, P)` with an untyped integer and an untyped
float, the call of two type parameters with the first type argument
given, a type parameter over the interface of five methods with the
defined type that has them, and `[]P` with an `int`, which fails.
Both programs print how many type arguments they inferred, and both
write the text of the error in the last case, because Go's inference
writes it. Their rows are lowest medians of five runs on 2026-12-09:
`inst/make` read 370,730 and 3,603,549 in the same runs,
`member/method` 36 and 54, and `missing/none` 132 and 304.

The `expr` rows write an expression that was parsed before, as an
error of the checker names it: `x`, `f(a, b.c[i], x + y*z, s...)`,
`func(a, b int, c ...string) (n int, err error) { return }`, which
is written as its type and the word `literal`,
`map[string][]struct{a, b int; c chan<- func(x T) error}`, `x` in
1,000 parentheses, and `x + "a" + "a"` with 1,000 times `"a"`, which
is 1,000 deep too. Both programs print the length of the text. Their
rows are lowest medians of five runs on 2026-12-09: `inst/make` read
377,823 and 3,649,302 in the same runs, `member/method` 37 and 56,
and `missing/none` 134 and 298.

What bounds them: the first four make one allocation, the text, and
run 406, 1,894, 1,909 and 1,970 instructions. Go allocates its
buffer and the text. The first version here kept every piece of an
expression in a list before it wrote it, made 2, 7, 8 and 7
allocations and ran 546, 4,414, 5,380 and 5,175 instructions: it was
ahead of Go for the name alone (35 ns against 56) and behind for the
others (286 against 213, 370 against 207, 343 against 185). Now the
writer calls itself as Go's does and writes a piece when it is said.
That alone left the function literal and the type behind Go (212
against 161, 200 against 156), because each name and literal was
made a text of its own, a quarter of the instructions. The writer
now copies bytes and makes one text at the end.

The last two rows are behind Go and stay there. An expression is
written on the stack down to 160 deep, and from a list below that,
so that a source 100,000 deep, which the parser takes, cannot run
out of stack. Go's stack grows. From the list a level of
parentheses runs 180 instructions and a level of the sum 480, where
on the stack they run 100 and 270: 150 additions take 40,206
instructions, 1,000 take 478,778. Four ways to make the list
cheaper were measured and one stayed (a text that waits is written
without the bookkeeping of a piece that says more). No error of a
real program names an expression that deep but for a generated sum
or concatenation of hundreds of operands, and that one costs 30
microseconds.

What bounds them: `infer/slice` runs 3,485 instructions and makes 5
allocations, of which one is the answer and the others are lists of
the unifier and of the walk for type parameters. A first version
ran 6,181 and made 16, over a third of its time: each walk and each
substitution had lists of its own, and every type that was found
was walked for cycles and substituted in. Now one inference has one
room for its walks, one substitution writes all parameters, and a
type with nothing inside is done when it is found. The other cases
went from 8,697 to 5,174 (`two`), 11,275 to 8,844 (`core`), 5,797 to
2,871 (`untyped`), 7,365 to 4,439 (`given`), 8,602 to 5,327
(`methods`) and 2,902 to 1,868 (`fails`, without its text). Go's
side was not profiled.

The older cases were counted against a build of the commit before.
They run the same, but for three: the text of a function runs 4,313
instructions against 4,363, the missing method of an interface 15
fewer of 3,000, and the text of a defined type 1,032 against 1,020.
The qualifier has a third way to write a package, for the checker's
errors, and is one function for the text of a type and of an
object. It is no longer put into the writer of a type name, and a
hint to inline it changed nothing.

What bounds these: `impl/methods` is `missing/none`, the search for
each of five methods, and 720 instructions around it of 3,730 for
the underlying types, the type set and the tests that come first.
`impl/terms` compares the type with three terms and then asks
whether the terms and the type are comparable, 2,150 instructions,
and `impl/comparable` walks the eight fields in 1,710. Go takes the
same steps, and its side was not profiled. `valid/make` is the
substitution in the constraint, the check, and the hash and the entry
of an instance, 240 ns for each, where Go writes the instance as a
text to find it. `core/union` read 44 ns at first against 28 for
Go: the terms of the type set were copied out of the store for each
question. `specific` now hands out the kept set, which also spares
`has_nil` and `all_basic` of a type parameter the copy, and the case
runs 436 instructions. It is level with Go, because both read a kept
set and compare two slice types.

The older cases were counted with callgrind against a build of the
commit before, in a program built like the workspace. The text of a
function type and of a function run 4.0 and 3.0 in 100 fewer
instructions, because a parameter without a name is one step where
it was two. The text of a struct and of a map of structs run 0.6 and
0.5 in 100 more (26 of 4,150), which is the test for a field to mark
with its package. The lookups, method sets, missing methods,
identity and `comparable/struct` run the same instructions as
before.

What bounds the methods of instances: a method of an instance is the
substitution in its function type, a copy of the receiver and a copy of the function,
160 to 170 ns here on top of the instance and 630 to 1,050 in Go
over two runs, which allocates each and takes a lock. A lookup finds the name among the methods of
the generic type and then reads the place of the instance, 12 ns more
than in a type that is no instance. The method set of an instance
first asks whether every place is made, which a type that is no
instance does not need, so three methods take longer than five of
`mset/named`. Go makes a map and a selection for each method.

The cases of fields and methods above them were measured against a
build of the commit before in the same runs, twice, and read between
0.96 and 1.06 of it, but for `missing/all` at 1.12 both times (142 ns
against 127). Counted with callgrind they run between 4.3 in 100
fewer and 2.9 in 100 more instructions: a defined type that the walk
enters is asked whether it is an instance, twice, which is 14
instructions. `missing/all` runs the fewest of all against before and
reads 2 in 100 slower in a second program, so its 12 are where the
code lies.

The first version read 3 to 24 in 100 slower in those cases, and the
instruction counts did not show it, because the scratch program they
were counted in was built without the link-time optimisation that the
workspace builds with. Built like the workspace it showed 3 to 21 in
100 more instructions. Four things had moved: `Wanted::is` was no
longer put into the loop over the fields, because the lookup around
it had grown (it is now two comparisons, with the rest in functions
of their own); a method set called `Table::add` from two places, so
it was no longer part of the loop (`methods::listed` now gives one
list for both); a defined type was copied out of its arena where it
is now read in place; and the path of an alias sat in the way of the
common one. Count instructions in a program that has the `[profile.release]`
of the workspace. The counts of the run for instances were taken
again that way: between 2.5 in 100 fewer and 1.9 in 100 more than
before it.

What bounds an instance: making one is a hash of the generic type
and the argument, a lookup in the table of the context, a `Named` and
an entry, and expanding it is the substitution, which copies the
struct, four of its eight fields and the three types that name `P`,
and finds the instance itself for `*G[P]`. That is 360 ns for both. Go writes the
instance as a text to find it, takes a lock for the expansion and
allocates each piece. Finding an instance again is the hash and one
comparison of the arguments. Two instances are compared by their
generic types and arguments without looking into them, in both. One
of the 100,000 instances holds 670 bytes here and 1,040 in Go, most of
it the struct and its fields.

In that run the older cases were measured against a build of the
commit before, three times over. They read between 9 in 100 faster
and 13 in 100 slower, and a few read slower each time:
`comparable/struct` by 16 to 20 in 100, `lookup/parent`, `same/deep`
and two of the texts by 5 to 13. Counted with callgrind, six of
them run between 0.1 and 2.3 in 100 more instructions than before
(`comparable/struct` 2.3, `same/deep` 1.9, the text of a defined type
1.4, `lookup/parent` 0.7, the text of a struct 0.5, `same/struct`
0.1), so most of what the clock shows is where the code lies in the
program, as it was for `comparable/struct` in the run before. A first
version was slower for real: every size, lookup
and text of a type took 16 to 61 instructions more for each call,
because `Compare::new` and the new arms for instances were put into
the callers. `Compare::open` now returns at once for a defined type
that is read plainly, an instance without an underlying type is
handled in a function marked cold, and what the text of a type writes
in brackets is a function of its own. The text of a defined type
without brackets costs 15 instructions more than before, of 1,100.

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

For instances, 397 one-line breaks of the lines that were added or
changed in twelve files of `src/` (instance, typehash, subst,
instantiate, expand, tparams, compare, identical, typestring, sizes,
predicates and construct) were run on 2026-12-09: 186 fail a test, 7
of them by running out of time, 204 do not compile, and 7 pass. The 7
change no answer:

- 4 are a branch that no id of this store reaches: a defined type or
  an instance without an entry.
- 1 gives every second context a number that is not used.
- 1 asks the last type parameter of a function type where the first
  is asked whether the function type is the one being instantiated.
  They are all replaced or none is.
- 1 lets the count of running expansions fall by two, which moves
  where the limit of 100 is met and nothing else.

The 7 that run out of time leave an instance wanted for ever, so
`settled` asks again without end.

The first run had 125 of 474 that passed and the second 73 of 418.
What they showed to be unneeded is gone: clearing the context of an
instance after it is expanded, a count before every list in the hash
(only a tuple needs one), marks between the kinds of type in the hash
(the kind is hashed), a parameter of `new_signature`, an arm for a
method without a function type, and three copies of one function in
`Subst`. Some 30 programs and pairs for the recorder and 6 unit
tests were added, and the recorder now observes the receiver of a method, the
object a copy was made from, whether a type inside itself comes back
to one type (`back=`), and whether a context gave the same instance
twice (`one=`). Two breaks survived because handwritten programs were
wrong, which `src/tests/CLAUDE.md` tells.

For the methods of instances, 119 one-line breaks of the lines that
were added or changed in thirteen files of `src/` (methods, instance,
expand, lookup, methodset, embedded, selection, construct, subst, id,
under, compare and arena) were run the same day: 57 fail a test, 22
of them by running out of time, 58 do not compile, and 4 pass. The 4
change no answer:

- 2 change how many defined types a walk keeps without memory of its
  own.
- 1 lets a walk go into an instance that is identical to one it was
  in until it has met more than three defined types. It finds nothing
  new there and ends later.
- 1 puts what is wanted of an instance one bit higher in its number,
  above the 32 bits of the instance either way.

The 22 that run out of time leave a method wanted for ever, or never
make it, so `settled` asks again without end.

The first run had 7 of 89 that passed. One check they showed to be
unneeded is gone (an index past the methods of the generic type,
which the places answer). 8 programs for the recorder and 3 unit
tests were added, and the recorder got the word `method`, which makes
one method of an instance in the middle of a program. With it Go
showed that an instance which has made all its methods keeps them
when the generic type gets another, which the first version had
wrong.

For what implements what, 241 one-line breaks of the lines that were
added or changed in nine files of `src/` (implements, causes,
commonunder, instantiate, typestring, objstring, predicates, terms
and construct) were run the same day: 87 fail a test, 154 do not
compile, and none passes. A one-line break cannot take a whole test
out of `implements`, so 43 larger ones were made by hand (a test
dropped, a branch dropped, two arguments the other way round): 39
fail a test and 4 pass. The 4 change no answer:

- 1 drops the test that a term is of a type that is its own
  underlying type before the term is tried with a tilde. No type is
  under a defined type, so the try fails without it.
- 1 asks the type itself where its underlying type is asked whether
  it points to an interface, which asks the underlying type again.
- 1 reads the element of the second channel type under the
  substitution of the first, and a type set that is kept has none.
- 1 writes the methods of "have" and "want" as package `unsafe` sees
  them where full paths are written, which differs for
  `unsafe.Pointer` alone.

The first run had 6 of 237 that passed, and the first 42 by hand had
10. What they showed to be unneeded is gone: a second test for a
struct in the search for embedded invalid types, the way a missing
method is asked for a type assertion (`lacking` now asks one way),
the test whether the interface of a missing method points to an
interface, a branch for terms with a tilde in `src/commonunder.rs` and
in `has_nil`, and one of two tests for full paths in the writer. 7
programs for the recorder and 5 unit tests were added: a type whose
type set Go panics for under the interface of every type and as a
type argument, two channel types of one direction, `~N` of a defined
type, the functions of the API with what is no interface, and the
texts as a package sees them.

For unification, 331 one-line breaks of the lines that were added or
changed in six files of `src/` (unify, unifyfaces, bindings,
identical, ids and lookup) were run the same day: 133 fail a test,
187 do not compile, and 11 pass. As for `implements`, 77 larger ones
were made by hand (a test dropped, a branch dropped, a mode or an
argument changed): 74 fail a test and 3 pass. The 14 change no
answer:

- 3 say yes where Go has panicked already: for a union, for a method
  without a type, and for no type against an interface.
- 5 are a branch that no id of this store reaches: a defined type or
  an object without an entry.
- 3 decide which of two equal ways is taken: which of two interfaces
  with as many methods is searched in the other, whether each
  method is searched from the start of the other list, and whether
  `same_id` answers at once for an exported name of two packages.
- 1 is the one of the lookup that moved with its lines: whether a
  defined pointer type is looked up as a value with an address.
- 1 unifies the function types of two methods as in an assignment
  where they are to be the same, which is one thing for what is
  inside a function type.
- 1 asks whether a type is a type parameter that the unifier does
  not bind where it asks whether it is a type parameter. The ones it
  binds were met before.

The first run had 13 of 306 that passed, and the first 77 by hand
had 9. What they showed to be unneeded is gone: a place without an
entry in `Bindings`, and its early answer for two type parameters
that share a type. 14 programs for the recorder were added: 60 pairs
and 60 parameters side by side (nothing had shown that the depth
goes down again), a function type 50 deep without parameters, a
channel with a direction behind an alias, two defined interfaces
with the same methods, a type parameter that stands for one that is
not bound, a method with type parameters of its own, and two cycles
that go through the underlying type which the type set of a type
parameter shares.

For inference, 340 one-line breaks of the lines that were added or
changed in fourteen files of `src/` (infer, inferunify, uninferred,
parameterized, cycles, inside, subst, nesting and what they changed
in the unifier, the missing methods and the texts) were run the same
day: 92 fail a test, 239 do not compile, 6 pass, and 3 never end,
which the tool stops: they take the exit from the loop of the
simplification or of the constraints. 116 larger ones were made by
hand: 112 fail a test and 4 pass. The 10 change no answer:

- 3 say yes where Go has panicked already or where no id of this
  store leads: after a type that is none, and a defined type without
  an entry.
- 2 are about a place that is always there or a kind of type that
  no caller hands over: the place of a type parameter in the list of
  what was found, and what is inside a type that has nothing inside.
- 1 takes a type parameter without a type for one that still has
  something inside, which only spares the early answer.
- 3 decide which of two equal ways is taken: which of the two types
  of a constraint's shared underlying type is unified with the other,
  and for the function types of two methods their order and whether
  they are unified exactly or as in an assignment.
- 1 drops the test for a failed substitution in the text of a
  mismatch. The parameter was substituted in once before, and no
  program was found where the second time fails alone.

The rounds before had 14 of 318 and 13 of 100 that passed, and the
breaks found two answers that differed from Go, which neither the
600,000 random calls nor the gate had shown. A generic function type
whose own type parameters are those of the call got new ones when
no type argument was known, so it no longer had a type parameter of
the call inside. And an interface that embeds a type parameter made
the substitution fail where Go's checker never asks for its type
set. What the breaks showed to be unneeded is gone: the tilde of a
shared underlying type, a filter and the alias in the search for
cycles, the test of a function type before it loses its type
parameters, and a count of the interfaces a walk is inside. 28
programs for the recorder were added (a field without a type that
one step alone meets, for each step; cycles through a method, an
embedded interface, a term and an alias; a type parameter listed
twice; generic function types over the type parameters of the call;
instances that only the last look expands; interfaces without a
type set) and 5 unit tests (the package in an error, arguments and
parameters that are not as many, more type arguments than type
parameters, a method without a type, and the room of a walk that is
used again).

For the text of an expression, 184 one-line breaks of
`src/exprstring.rs` were run the same day: 99 fail a test, 68 do not
compile, and 17 pass. 103 larger ones were made by hand, of which 55
give one text of the file another wording: 93 fail a test, 4 of them
by running out of stack, and 10 pass. The 27 change no text:

- 18 move the depth from which the pieces wait in a list, or stop
  counting the depth, so that the list is used sooner, later or
  always. Both ways write the same.
- 5 change how much room a text starts with.
- 3 let a piece wait in the list that could be written at once.
- 1 asks for the third index of a slice expression where the flag
  for it is asked, which the parser sets together.

The first version, which kept every piece in a list, had 100
one-line breaks of which none passed, and 100 by hand of which 3
passed and one showed a gap: nothing had a cut-off encoding in a
literal, which is one U+FFFD for each of its bytes and not one for
all. 8 sources for the recorder and a case of a unit test were
added. What the breaks cannot show is in the test: every record is
written with the list from the depths 0 to 3 as well, because no
recorded source is 160 deep.

For the types that a checker declares late (`src/late.rs` and the
cells of `src/arena.rs`), 21 one-line breaks and 17 by hand were run
with the breaks of `gocheck` on 2026-12-09, against the tests of both
crates: `../gocheck/CLAUDE.md` has the tally. A dropped line there
mostly does not compile, so the breaks by hand count. Some of them
passed until `src/tests/late.rs` and the test of every basic type in
`src/tests/same.rs` were written.
