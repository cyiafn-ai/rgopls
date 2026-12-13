# crates/gotypes/src/tests

- `mod.rs` has the tests of the universe and of the sizes of `Type` and
  `Object`.
- `alias.rs` is Go's `TestIsAlias`, from `object_test.go` of `go/types`
  in the third-party tree. The other tests of that file need the
  checker.
- `machine.rs` is `Machine`, which runs a program of types as the
  recorder's `run` does: a stack of types and objects, and the words
  that make a plain type.
- `words.rs` is the words that make more: structs, signatures,
  interfaces, unions, objects, declared types and their setters.
- `scopes.rs` runs a program of scopes.
- `sets.rs` says what is observed of a type for `set` (the predicates
  and the type set) and of two types for `same` (identity both ways
  round, without tags, and `max_type`).
- `sizes.rs` says what is observed of a type for `size` (alignment,
  size and the offsets of the fields of a struct, for five pairs of
  compiler and architecture) and of a compiler and an architecture for
  `sizesfor`, and tests what Go measures with when it is told nothing.
- `same.rs` tests identity and the predicates where the records do
  not reach: function types read under a substitution that both get
  new type parameters, interfaces inside themselves, objects with a dot
  in the name, a struct field without a type, a constraint for a type
  that is no type parameter, and every basic type through the short
  ways of `comparable` and `identical`.
- `members.rs` says what is observed of a type for `look` (the
  lookup of each of its names by three askers, of a value with and
  without an address), for `mset` (its method set and that of the
  pointer to it) and of a type and an interface for `missing`.
- `selects.rs` tests the lookup where the records do not reach: a
  method that has no type yet and only remembers whether its receiver
  is a pointer, which a checker makes and Go's API cannot,
  `missing_method` asked with what is no interface, a name found in
  other letters by `lookup_any_case` alone, and the text of a method
  expression, whose first parameter is the receiver with its name,
  as Go 1.27 writes it.
- `generic.rs` is the words that make instances (`keep`, `load`,
  `inst`, `method`) and says what is observed of a type for `inst`
  and for `meth`.
- `instances.rs` tests instances where the records do not reach: 34
  type arguments of which no two may have one hash, a type inside
  itself that has none, an instance that is found again and makes no
  type, an expansion 100 and 101 deep through embedded interfaces
  with the note of the one too deep, names that stand for each
  other 300 deep, which are followed in a loop, an instance that
  failed, and which of two contexts is asked first.
- `methods.rs` tests the methods of instances where the records do
  not reach: a lookup makes the one method it finds, a method set is
  asked once more for all methods of an instance, and a type that is
  not defined has no methods.
- `implementing.rs` says what is observed for `impl`, `sat` and
  `assert` of the two types on top, for `core` of the type on top and
  for `valid` of an instantiation.
- `satisfies.rs` tests what implements what where the records do not
  reach: the functions as a caller has them, the texts as a package
  sees them, with full paths where Go writes those, and what is asked
  with a type that Go's functions do not take.
- `unifying.rs` says what is observed for `unify`: it reads the last
  word of the program, makes the unifier and writes its answers and
  what the type parameters stand for. It also tests what the records
  cannot ask: a type parameter that the unifier does not bind, and
  more types than type parameters.
- `inferring.rs` says what is observed for `infer`: it reads the last
  word of the program, takes the call from the stack and writes the
  type arguments or Go's error, and then each argument whose type
  the inference changed.
- `inferred.rs` tests inference where the records do not reach: two
  type parameters that share a type and get untyped arguments of two
  kinds, the context that finds an instance again, the package in
  the text of an error, an invalid argument, arguments that are not
  as many as the parameters, more type arguments than type
  parameters, a method without a type, and the room of a walk for
  type parameters that a second walk uses.
- `watched.rs` tests what a checker of source tells the computation
  of a type set and hears from it: nothing is noted while no checker
  reads, a method twice is noted and taken once, an element that
  is no interface is left out before go1.18 unless the interface has
  no places, and a constraint of another package is left out too.
- `bounds.rs` tests the type parameters that a checker declares
  before it reads their constraints: the need a question notes, the
  interface a constraint is put into, and the stray.
- `late.rs` tests the types that a checker declares before it reads
  their right-hand sides: that every type on the way keeps what was
  found under it, that a type nobody asked follows its right-hand
  side, the three questions after which a store is stuck, and that
  two aliases without a right-hand side are identical to each other
  alone, and that a lookup and a method set end in two structs
  without names that embed each other, where Go's lookup never
  does. No
  record reaches them: the recorder makes types through Go's
  constructors.
- `exprs.rs` is Go's `TestExprString`, which reads the table of
  `exprstring_test.go` of `go/types` in the third-party tree, says
  what is observed for `expr`, and tests the text of an expression
  where the records do not reach: no expression, bytes that are
  written after others, bytes that are no UTF-8, and expressions
  100,000 deep and 2,000 deep with pieces of every kind.
- `recorded.rs` says what is observed of a result and compares it with
  Go's answers.
- `recorded.tsv` is what the recorder wrote with `-gate types`, and
  `members.tsv` what it wrote with `-gate members`: the records of
  `look`, `mset` and `missing` of the same run. `generics.tsv` is
  what it wrote with `-gate generics`: the programs of the same run
  that make instances. `methods.tsv` is what it wrote with
  `-gate methods`: the programs of generic types with methods.
  `implements.tsv` is what it wrote with `-gate implements`: the
  records of `impl`, `sat`, `assert`, `core` and `valid`.
  `unify.tsv` is what it wrote with `-gate unify`: the records of
  `unify`. `infer.tsv` is what it wrote with `-gate infer`: the
  records of `infer`. `exprs.tsv` is what it wrote with
  `-gate exprs`: the records of `expr`. They are eight files because
  one would be over the megabyte that a file read into a test may
  have.
- `text.rs` tests what Go's API cannot make or the records do not
  reach: a type nested 100,000 deep, a type inside itself or inside any
  type around it, an empty union, many names, the places names start
  at, methods added to two types in turn.
- `fields.rs` tests which fields `new_struct` refuses: a name twice
  among few and among many fields, blank fields, names with a dot, two
  packages with one path.
- `arenas.rs` tests what a store, a package, a scope and an object start
  with, that an id of another store names nothing, how a list grows
  in its pool, that a constant takes its value after it is made, and
  that the flags of two kinds of basic type join.

A record is what is observed and a program, then Go's answer. A program
of types is words run on a stack: `basic:2` puts `int` there, `slice`
takes a type and puts the slice of it there, `field:1:x:0` takes a type
and puts a field `x` of package 1 there. `text` records the text of
what is on top, with full paths and as package 1 sees it. `more`
records what Go's methods say of it: of an object its id, the scope it
is declared in and what its kind adds (the value of a constant, the
package of a package name), of a type its underlying type and the parts
of its kind. A
program of scopes starts with `scopes`: `scope:1:10:90` makes a scope
in scope 1, `ins:2:x:15` declares `x` there, and `look`, `lp`, `inner`,
`has`, `names`, `kids` and `parent` ask. Where Go panics the answer is
`panic`.

`set` records of the type on top whether it is comparable and has nil,
which kinds of basic type it is and all its types are, eight
predicates as bits, its default type, and for an interface its type
set. `same` records of the two types on top whether they are identical
each way round and without tags, and `max_type`. The recorder reaches
the predicates that Go does not export by `//go:linkname`. It leaves
out a `set` of something that is no type, and a `same` where Go panics
inside its substitution, which this crate does not have.

`size` records the alignment and the size of the type on top as
`8/16`, and of a struct the offsets of its fields after them as
`8/16/0,8`, once for each of gc on amd64 and 386 and gccgo on arm, m68k
and amd64: both ways to lay types out, with words of 4 and 8 bytes and
largest alignments of 2, 4 and 8. A `!` stands where Go panics for one
of the three. `sizesfor gc 386` records what `SizesFor` knows: the
size of a word, the alignment of `int64` and the size of a struct that
only the gc compiler rounds up, or `nil`. Packages 4 and 5 of a
program are `sync/atomic` and `internal/runtime/atomic`, for the empty
struct `align64`.

`look` records of the type on top what `LookupFieldOrMethod` finds
for the first six names the program gives to fields, functions and
types, and for `_` and `Missing`: `a@1false=[0 1] true field a int
field (T) a int` is the name, the asking package (1, 2 or none as 0)
and whether the value has an address, then the indices, whether a
pointer was on the way, the object and the text of the selection.
`A[0 1]` is an ambiguous name with the indices Go returns, `P` a
method that needs a pointer, `!` a panic, and a name that is not found
is left out. `mset` records each method of the method set that way,
then what `Lookup` finds for the names, for the type and after ` | `
for the pointer to it. `missing` takes a type under an interface and
records the id of the method that `MissingMethod` and the checker's
`missingMethod` name, whether its type is wrong and which of the seven
reasons the checker has, for `static` false and then true (`=` where
both are the same). The recorder reaches `missingMethod` by
`//go:linkname`, checks that `MissingMethod` returns the same, and
records `!` for a top that is no interface, which only `missingMethod`
can be asked with and panics for.

`keep:3` keeps what is on top as number 3 and leaves it there, and
`load:3` puts it there again. `inst:2:1` takes two type arguments and
the generic type below them and puts the instance there, found by
context 1 of three that a program has, or by a new one for 0. A
program that makes an instance is recorded as `text`, `more`, `set`
and `size`, and as `inst`: the text of the type, what it was made
from with the numbers of type arguments and type parameters
(` of=G args=1 params=1`, and for an alias its right-hand side), then
what is in its underlying type, each field, parameter and method as
`{var x int recv=T from var x P}` with the receiver a method has and
the object it was copied from, and the type set of an interface. For
a defined type ` back=2` says after how many defined types behind
first fields, pointers and elements the type itself comes again, up to
6, or -1. ` one=true` says that the type below the top is the same
type as the top, not only an identical one: a context gave the first
instance again. The programs of two types are recorded as `same` and
`inst`.

`meth` records the methods of the defined type on top as
`Named.NumMethods` and `Named.Method` give them, the last one first:
`n=2`, then each method as an object with its receiver and the method
it was made from, the numbers of type parameters of its receiver and
of its own, its parameters and results the same way, and
` again=true` when the method is the same object when it is asked for
once more. `method:1` asks the defined type on top for its method 1
in the middle of a program, which an instance makes then, and leaves
the type. `roll:2` puts what is on top below the two under it, which
is how a receiver gets below type parameters that were made after it.
A program of methods is recorded as `meth`, `look` and `mset`, a
struct that embeds its instances as `look` and `mset`, and each with
an interface as `missing`.

`impl` takes a type under what it is to implement and records two
answers: what `Implements` says, or `-` where the type on top has no
interface under it, and what the checker's `implements` says with
its cause, as `true` or `false` and the whole error. `sat` is the
same for `Satisfies` and a constraint. `assert` takes a type under
an interface and records `AssertableTo` and the checker's
`assertableTo` with its cause. A `!` stands where Go panics for one
of the two. `core` records the underlying type that the type set of
the type on top shares, or `none` and Go's error. `valid` ends in a
word of its own, `check:2:1`, which takes two type arguments and the
generic type below them and instantiates with validation by context
1: `ok` and the instance, `arg=1` and the error for the type
argument 1, or `refused` and the error for a count that is wrong.
Every program of members and of methods with an interface is
recorded as `impl`, `sat` and `assert` too, every program of types
as `core`, and every program that ends in `inst` again as `valid`.

`unify` ends in a word of its own too, `nify:2:1:1:02`: two type
parameters lowest on the stack, which the unifier binds, one type
above them that the first starts with (`niltype` for none), whether
interfaces are inferred from, and a pair of types for each digit
after the last colon, which is the mode the pair is unified in (0
loosely, 1 as in an assignment, 2 exactly, 3 both). The answer is
`t` or `f` for each pair, then each type parameter as `P=int@0`,
what it stands for (`-` for nothing) and the first type parameter
that shares its type, then `?1` for how many have no type, or
`panic`. Every pair of a `same`, an `impl` and a `missing` is
recorded as three of these without type parameters.

`infer` ends in `fer:2:1:1:0:74`: two type parameters lowest on the
stack, one type argument above them (`niltype` for one that is not
given), whether interfaces are inferred from, whether the call is the
other way round, and for each digit after the last colon the type of
a parameter and the type of its argument. The digit is the mode of
Go's operand: 0 is invalid, 4 a constant, 5 a variable, 7 a value.
The answer is `ok` and the type arguments, `none` where Go returns
none without an error, `err` and Go's message, or `panic`, and then
` !0=TYPE` for an argument whose type reads differently afterwards.
The texts are as the checker writes them for package 1, the
arguments are named `a0`, `a1`, and a type parameter is declared at
`-`. The recorder makes a checker for package 1 and reaches its
`infer` by `//go:linkname`, with copies of the checker's `operand`
and error to hand it. For a call without interface inference it sets
the checker's Go version to 1.20. It asks 24 times when untyped
arguments of two kinds are among the arguments and leaves the record
out when Go's answers differ.

`expr` is no program of types. Its one word is a source, with `%`
and two digits for a byte that is not a visible character. The
source is parsed as an expression, as Go's `ParseExprFrom` does
without a mode, errors or not. The answer is the text of what the
parser gives, then the text of every expression in it, the
expression itself too, sorted by their bytes, a line each. So one
record asks for the text of each name, key and value, field type and
statement of a function literal that the source has, which the text
of the whole leaves out. The recorder writes U+FFFD for a byte that
is no UTF-8. No source of a record is nested as deep as the writer
calls itself, so the test writes each text five times: as a caller
gets it, and with the list of waiting pieces from the depths 0, 1, 2
and 3. Where one of those differs the answer says so.

`settype` gives the variable on top the type below it, after what
the variable is in was made. That is the one way to an interface
that is inside itself without a defined type between, which Go's
checker makes and its API does not. The recorder reaches the field
by `//go:linkname`.

The answers are compared after making what a question left wanted,
as often as it takes: `fulfil` after each answer, which is what
`settled` does.

After a panic the recorder runs the program again before it asks the
next question of a `look`, `mset` or `missing`. Go's types can be
half made after a panic: an interface keeps the set of every type
once Go panicked for its type set, so the second lookup would find
nothing where the first panicked. Here what failed stays failed.

Go refuses two things that the programs of members avoid: a defined
type over a defined type (`NewNamed` panics) and a method of another
package than its type (`AddMethod` asserts it).

A new function gets a word in the recorder (`types.go` or `scopes.go`
under the crate's `tools/gofixtures`) and in `machine.rs`, `words.rs`
or `scopes.rs`. A break of the sources that no test catches gets a
program in `written`, `fixedScopes`, `writtenSets`, `writtenPairs`, `writtenSizes`,
`writtenMembers`, `writtenMissing`, `builtMembers`, `writtenGenerics`,
`writtenGenericPairs`, `writtenMethods`, `writtenEmbedded`,
`writtenWanting`, `writtenImplements`, `writtenCores`,
`writtenValid`, `writtenUnify`, `writtenInfer` or `writtenExprs` of
the recorder, and the gate's files are recorded again.

A word that keeps what it reads on the stack is easy to get wrong:
seven handwritten programs of two function types left a type
parameter below the second, so they compared the wrong two types and
no break of the comparison failed them, and two more ended in the
recorder's machine and recorded a panic that was not Go's. Read Go's
answer for a new program before trusting it.
