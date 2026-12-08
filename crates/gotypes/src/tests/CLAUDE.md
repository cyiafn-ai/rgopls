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
  that is no type parameter.
- `members.rs` says what is observed of a type for `look` (the
  lookup of each of its names by three askers, of a value with and
  without an address), for `mset` (its method set and that of the
  pointer to it) and of a type and an interface for `missing`.
- `selects.rs` tests the lookup where the records do not reach: a
  method that has no type yet and only remembers whether its receiver
  is a pointer, which a checker makes and Go's API cannot, and
  `missing_method` asked with what is no interface.
- `recorded.rs` says what is observed of a result and compares it with
  Go's answers.
- `recorded.tsv` is what the recorder wrote with `-gate types`, and
  `members.tsv` what it wrote with `-gate members`: the records of
  `look`, `mset` and `missing` of the same run. They are two files
  because one would be over the megabyte that a file read into a test
  may have.
- `text.rs` tests what Go's API cannot make or the records do not
  reach: a type nested 100,000 deep, a type inside itself or inside any
  type around it, an empty union, many names, the places names start
  at, methods added to two types in turn.
- `fields.rs` tests which fields `new_struct` refuses: a name twice
  among few and among many fields, blank fields, names with a dot, two
  packages with one path.
- `arenas.rs` tests what a store, a package, a scope and an object start
  with, that an id of another store names nothing, and how a list grows
  in its pool.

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

Go refuses two things that the programs of members avoid: a defined
type over a defined type (`NewNamed` panics) and a method of another
package than its type (`AddMethod` asserts it).

A new function gets a word in the recorder (`types.go` or `scopes.go`
under the crate's `tools/gofixtures`) and in `machine.rs`, `words.rs`
or `scopes.rs`. A break of the sources that no test catches gets a
program in `written`, `fixedScopes`, `writtenSets`, `writtenPairs`, `writtenSizes`,
`writtenMembers`, `writtenMissing` or `builtMembers` of the recorder,
and the gate's files are recorded again.
