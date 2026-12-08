# crates/gotypes/src

- `lib.rs` names the modules and exports their items.
- `id.rs` is the ids: `TypeId`, `ObjId`, `ScopeId`, `PkgId` and the ids
  of the side tables, each a number from one in four bytes, and `List`,
  a run of items in a pool, with `append` and `extend`.
- `names.rs` is `Names`, which holds every name once and gives it a
  `Name`, and `Mix`, the hasher of the tables.
- `basic.rs` is `Basic`, the predeclared types in Go's order with their
  `Info`, and `byte` and `rune`.
- `types.rs` is `Type`, the 16 bytes of a type, the larger kinds that
  live in side tables (`Signature`, `Interface`, `Named`, `Alias`), and
  `Types`, the arena with its pools.
- `object.rs` is `Object`, what a name is declared as, its `ObjKind`,
  and `Objects`, the arena with the values of constants.
- `scope.rs` is `Scope` and `Scopes`: the tree of scopes and one table
  of every declaration.
- `package.rs` is `Package` and `Packages`.
- `store.rs` is `Store`, which owns the arenas, and the universe it is
  made with: Go's `universe.go`.
- `declare.rs` is what touches more than one arena for a package or a
  scope: `new_package`, `new_scope`, `insert`, `lookup_parent`,
  `innermost`, `names`, and Go's `Id`.
- `construct.rs` is the constructors that check or change something:
  `new_struct`, `new_signature`, `new_interface`, `new_named`,
  `new_alias`, `new_type_param` and the setters.
- `under.rs` is `under`, `unalias` and `as_named`, which ask a
  `Compare` for a type that is read without a substitution.
- `typestring.rs` is the text of a type: Go's `typestring.go`.
- `nesting.rs` is `Nesting`, a list of what a walk is inside or has
  met: the types the writer of a text is inside, the types
  `comparable` has seen, the ids of fields.
- `ids.rs` is the id of an object as a pair of numbers: `same_id`,
  `same_pkg`, `Ids`, the set that finds a second object of one id,
  `distinct`, and the order Go sorts methods in.
- `compare.rs` is `In`, a type read under a substitution, and
  `Compare`, the state of one question about types.
- `terms.rs` is the lists of type terms: Go's `typeterm.go` and
  `typelists.go`.
- `typeset.rs` is the type set of an interface: Go's `typeset.go`.
- `identical.rs` is `identical` and `identical_ignore_tags`: Go's
  `comparer`.
- `predicates.rs` is the predicates of Go's `predicates.go`:
  `comparable`, `has_nil`, `default_type`, `max_type` and the tests of
  what kind a type is.
- `objstring.rs` is the text of an object and `is_alias`: Go's
  `ObjectString`.
- `tests/` holds the comparison with Go and the unit tests.

## The store

One `Store` is one type check. Every type, object, scope and package is
in an arena of the store and is named by an id, so a type is 16 bytes
that can be copied, a reference to a type is 4 bytes, `Option<TypeId>`
is 4 bytes too, and letting a store go frees everything at once without
a count or a cycle. An id is good only in the store that made it:
nothing checks that, and an id of another store names whatever has that
number here, or nothing.

A type that has more than 12 bytes of fields is a number into a side
table: `Type::Signature`, `Type::Interface`, `Type::Named` and
`Type::Alias`. What Go can change after it made the type (the methods
and the underlying type of a defined type, the bound of a type
parameter, the receiver a method gets from its interface) is changed in
place under the same id.

A list of fields, parameters, methods, terms or tags is a `List`: a
start and a length in a pool of the arena. `extend` grows the last list
of a pool in place, which is what adding methods one by one to a type
does, and copies any other list to the end.

The universe is made by `Store::new`, in the order of Go's
`universe.go`, so the basic types have fixed ids (`Basic::id`). That
costs about 2.3 microseconds for each store.

## Names and scopes

`Names` holds the bytes of every name once, in one buffer, with a table
from text to `Name`. A scope holds no table of its own: `Scopes` has one
table for the store, from the scope and the name to the object, and a
chain of entries for each scope that gives its objects in the order
they were declared. A scope without a declaration is 40 bytes. An
object may be in several scopes, as a dot import puts it.

The checker interns an identifier once and then asks each scope outwards
with two numbers, where Go hashes the text again for each scope.
`lookup_parent` does not search a scope that declares nothing.

`Names` keeps beside each name whether it is exported and whether it
has a dot, read from the text once when the name is made. The id of an
object is asked for every field of every struct and every method of
every interface, and needs both. Making a name costs a tenth more for
it, and `new_struct` no longer reads a text.

`Mix` multiplies eight bytes at a time and joins both halves of the
product. The first table of names started from an FNV hash shifted
right: names that differ in their last letters then met in a few
places, every search walked them, and declaring 1,000 names took 22
times longer. No test saw it, so `tests/text.rs` now counts the places
that names of six shapes start at.

## The text of a type

Go's writer calls itself for each type inside a type. A type can be
nested deeper than the stack, so `Writer` keeps the work that is left
in a `Vec` of `Step`s and the types it is inside in a `Nesting`, which
is a list up to 32 types and a set beyond. A basic type is written at once
and needs neither. A type inside itself is `<cycle to *Kind>` as in Go,
which Go's own constructors cannot make but `Types::set` can.

Go's writer has two modes that are not here: the one that hashes a type
for a `Context` (`ctxt`, `tpSubscripts`, no parameter names), which
instances will need, and `pkgInfo`, which Go's own error messages turn
on to name the package of an unexported field.

## A type under a substitution

Go compares two generic function types by putting the type parameters
of one in place of those of the other, which makes new types. Here a
question about types does not change the store, so that it can be asked
of a shared store. `In` is a type and an `Env`, and the `Env` says what
the type parameters stand for: a frame of the `Compare` that maps the
type parameters of one function type to those of the other, or to new
ones that both sides share. `Compare::open` reads a type as Go's
`Unalias` reads it after `subst`:

- An alias or a defined type is not looked into, so the substitution
  ends there. A generic one that is not instantiated is the invalid
  type under a substitution, as in Go.
- A type parameter that stands for one of the store is that one, read
  without a substitution.
- A function type with type parameters inside a type that is
  substituted gets new type parameters in Go. Both sides bind theirs to
  the same number, and two of them are the same when number and place
  agree.

`identical` asks this way for every pair. Two types without type
parameters are never read under an `Env`, and `Compare::node` then
costs one lookup. A frame stays for as long as its `Compare` does, so
an `Env` never names another frame later. One question makes a frame
for each pair of generic function types it compares, which is few.

## Type sets

The type set of an interface is computed when it is first asked for
and kept beside the interface in a `OnceLock`, so `&Store` is enough,
as a nil `*Checker` is in Go. A set read under a substitution is
computed again each time and not kept. An interface that is inside
itself reads as every type while it is being computed, as in Go.
`Store::new` puts the set of `comparable` there, which cannot be
computed.

A set is its methods in Go's order, its terms (`Terms::All` or a list,
where the empty list is no type) and whether it is limited to
comparable types. `broken` says that Go panics while it computes the
set: a type parameter embedded in an interface or in a union. Then
`new_type_param` returns `None` and `set_constraint` returns `false`.
Go's interface is left with the set of every type after that panic.
Here the set keeps what could be computed and stays `broken`.

`identical`, the type sets and `comparable` call themselves for each
type inside a type, as Go does. A type nested deeper than the stack
needs a thread with more room, as `gosyntax::parser` has for deep
sources. Two interfaces inside themselves are compared as Go does it,
by the pairs of interfaces the comparison is inside (`Pair` in
`identical.rs`). On any other type that `Types::set` put inside itself
without a defined type on the way, they do not return.

## Differences from Go

- Where Go panics a constructor returns `None` or `false`:
  `new_interface` for a method without a function type and for two
  unexported methods of one name of which one has no package (Go's
  sort then compares a nil package), `new_type_param` for a constraint
  whose type set Go panics on.
- Where Go panics in a predicate, the predicate here leaves the part
  out and answers: `comparable` of a struct that has a field without a
  type, the underlying type of a type parameter without a constraint.
  The recorded answers are compared through `Compare::broken`, which
  is for tests.
- Go panics inside its substitution when it compares two generic
  function types of which one has a type parameter without a
  constraint. Here no constraint is identical to no constraint and to
  nothing else. The recorder leaves those out.
- `identical` is not symmetric where Go's is not: Go puts the type
  parameters of the first function type into the second, so a second
  type that names a type parameter of the first as a free type can be
  identical one way round only.
- A channel direction has three values. Go's is an int and prints a
  fourth value as a channel without a text.
- A type inside a type is never nil, except where the field is an
  `Option`: the type of an object, a constraint, the parts of a
  signature.
- `Scope` has no comment and no `WriteTo`; `Package` has no cgo flag;
  an object is never lazy; `Builtin` has names only.
- `under` of a type parameter does not make an implicit interface. The
  constructors wrap the constraint when they bind it, as Go does later.
- An alias always knows the type it stands for, and a defined type has
  its underlying type or none. Go keeps the right-hand side of the
  declaration (`fromRHS`) and resolves both from it while it checks, and
  an interface has a flag for being complete. The first run of
  deliberate breaks showed that nothing here reads those, so they are
  gone: the checker brings back what it needs for a declaration that is
  not resolved yet.
- Two objects of one id are found by comparing numbers (`ids.rs`). The
  texts of the ids are compared only when a name has a dot, which is
  the one way two different names can make one id.

## Go facts that the code keeps

- Go's `termlist.norm` does not give the same list when it runs twice:
  `[int, MyInt, ~int]` becomes `[~int, MyInt]`. `intersect` therefore
  norms its result every time, as Go does.
- A union of more than 100 terms (`MOST_TERMS`) is left out of the
  interface that embeds it, and compared by itself it is the union of
  no type.
- `NewSignatureType` lets a variadic parameter be a type parameter
  when the first slice among its types matches the others. A type
  before the first slice passes, whatever it is, and a string counts as
  `[]byte`.
- The types `comparable` has seen are never taken off its list, so a
  type met a second time is comparable where it is.
- `has_nil` and `all_basic` take the underlying type of a term only
  where the term has no tilde.

## Not here yet

Method sets and the lookup of fields and methods, sizes, instances,
substitution that makes types, unification, core types
(`commonUnder`), and the checker. `Identical` with a `Context`, and
the `ignoreInvalids` mode of the comparer that unification uses, come
with those.
