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
- `under.rs` is `under`, `unalias` and `as_named`.
- `typestring.rs` is the text of a type: Go's `typestring.go`.
- `nesting.rs` is `Nesting`, the types the writer of a text is inside.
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

## Differences from Go

- Where Go panics a constructor returns `None` or `false`.
- There are no type sets yet. Go computes one when a type parameter
  gets a constraint and panics for a constraint that has none; here
  `new_type_param` takes any constraint. Go also lets a variadic
  parameter be a type parameter whose types are all one slice type;
  `new_signature` refuses every type parameter there.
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
- `new_struct` finds two fields of one id by comparing numbers, and
  compares the texts of the ids only when a field name has a dot, which
  is the one way two different names can make one id.

## Not here yet

Type sets, method sets and the lookup of fields and methods, identity
and the predicates, sizes, instances, substitution and unification,
and the checker. The recorder leaves out the programs where Go panics
while it computes a type set; take that out when type sets are in.
