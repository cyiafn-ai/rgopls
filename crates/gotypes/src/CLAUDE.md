# crates/gotypes/src

- `lib.rs` names the modules and exports their items.
- `id.rs` is the ids: `TypeId`, `ObjId`, `ScopeId`, `PkgId` and the ids
  of the side tables, each a number from one in four bytes, and `List`,
  a run of items in a pool, with `append` and `extend`.
- `names.rs` is `Names`, which holds every name once and gives it a
  `Name`, and `Mix`, the hasher of the tables.
- `basic.rs` is `Basic`, the predeclared types in Go's order with their
  `Info`, and `byte` and `rune`.
- `types.rs` is `Type`, the 16 bytes of a type, and the larger kinds
  that live in side tables (`Signature`, `Interface`, `Named`,
  `Alias`).
- `arena.rs` is `Types`, the arena of the types with its pools.
  `struct_of` adds a struct type without asking whether two fields
  have one name, for a checker that has refused such fields itself.
  `kept` makes a pointer, slice or array type once and gives the same
  one after, and `found_kept` finds it without adding: completion
  builds such types over the checker's and leaves the store as large
  as the first time.
- `object.rs` is `Object`, what a name is declared as, its `ObjKind`,
  and `Objects`, the arena with the values of constants. A constant is
  made before the checker knows its value, which `set_value` gives it.
- `scope.rs` is `Scope` and `Scopes`: the tree of scopes and one table
  of every declaration.
- `package.rs` is `Package` and `Packages`.
- `store.rs` is `Store`, which owns the arenas, and the universe it is
  made with: Go's `universe.go`. Its `next_pos` is the first position
  that no file of a package in the store has: the checker gives every
  file its place in one row, as Go's `FileSet` does. Its `var_sizes`
  is Go's `varSize` of each defined type that a checker has asked
  for: whether its size is not constant, kept for the packages that
  import the type. Its `recursive` says that a checker found a
  defined type to hold a value of itself: the type is invalid, but
  what was under it stays under it when something asked for that
  before, and only then can a size have no end.
- `declare.rs` is what touches more than one arena for a package or a
  scope: `new_package`, `new_scope`, `insert`, `lookup_parent`,
  `innermost`, `names`, and Go's `Id`.
- `construct.rs` is the constructors that check or change something:
  `new_struct`, `new_signature`, `new_interface`, `new_named`,
  `new_alias`, `new_type_param` and the setters.
- `under.rs` is `under`, `unalias`, `as_named` and `as_defined`,
  which ask a `Compare` for a type that is read without a
  substitution. `under` and `all_basic` answer a basic type before
  they make one, and `unalias` every type that is no alias: the
  checker of constants asks them 25 times for each constant, nearly
  always about a basic type, and the short way took 17 in 100 of its
  instructions away.
- `typestring.rs` is the text of a type: Go's `typestring.go`, with
  the two ways its error messages write a function type,
  `Qualifier`, how the package of a name is written (`Bare` writes
  none, for gopls's type-switch hover), and
  `Spelling`, a qualifier or the way a file would write a package,
  with the names its imports give to packages (x/tools'
  `FileQualifier`, for the server's hover). Every writer of types
  and objects takes `impl Into<Spelling>`.
- `typesteps.rs` is `Step`, a piece of the work of that writer, and
  what each kind of type plans.
- `tparams.rs` is `type_params`, the type parameters of a type, and
  the order in which Go writes a list of them with their constraints,
  which the text and the hash share.
- `nesting.rs` is `Nesting`, a list of what a walk is inside or has
  met, which finds an item again and says where it is: the types the
  writer of a text is inside, the types `comparable` has seen, the ids
  of fields and methods.
- `ids.rs` is the id of an object as a pair of numbers: `same_id`,
  `same_pkg`, `Ids`, the set that finds a second object of one id and
  the place of the first, and the order of two ids as texts, which
  Go sorts methods and method sets by.
- `compare.rs` is `In`, a type read under a substitution, and
  `Compare`, the state of one question about types.
- `terms.rs` is the lists of type terms: Go's `typeterm.go` and
  `typelists.go`.
- `typeset.rs` is the type set of an interface: Go's `typeset.go`,
  and `has_empty_type_set`, Go's `hasEmptyTypeset`, which looks at a
  set that is computed and computes none.
- `watch.rs` is `Watch` and `Found`: what a checker that reads source
  tells the computation of a type set (its package and the Go
  version) and hears from it (what Go's checker reports there).
  It also knows which type sets were kept inside a computation that
  has not ended whole (`leave`, `take_held`).
- `identical.rs` is `identical` and `identical_ignore_tags`: Go's
  `comparer`. Both answer two equal ids and two basic types at once
  (`at_once`), before they make a `Compare`. The unifier shares `Pair`, the two interfaces a
  comparison is inside, `of_elements`, the kinds of type that are
  made of element types alone, `matching_fields` and `same_origin`.
- `predicates.rs` is the predicates of Go's `predicates.go`:
  `comparable`, `incomparable_field` (the field that Go's error for
  a struct names), `has_nil`, `default_type`, `max_type` and the tests
  of what kind a type is, `specific_terms`, the terms of the type
  set of a type parameter that Go's `typeset` goes through, and for
  the crate `specific`, the type set
  whose terms a question about a type parameter goes through.
- `objstring.rs` is the text of an object and `is_alias`: Go's
  `ObjectString`, `object_string_as`, an object written with
  another type (gopls's hover of a type-switch variable),
  `method_string`, a function as gopls's hover writes it (with the
  name of its receiver and a space after it), and `func_string`, how
  an error message writes a method.
- `sizes.rs` is `Sizes`, the size and the alignment of a type and the
  offsets of fields for a compiler and an architecture: Go's
  `sizes.go`, `gcsizes.go` and `gccgosizes.go`. `is_endless` says
  whether a value of a type holds a value of a type that holds
  itself, which Go measures until its stack overflows, and
  `is_empty_array` whether Go's `Sizeof` is 0 before it looks at an
  element. `Sizes` must not be asked about an endless type: a
  checker asks `is_endless` first in a store that is `recursive`.
- `path.rs` is `Path`, the indices from a type to a field or a method
  of it: Go's `index` of a selection.
- `embedded.rs` is `Walk`, the walk through what a type embeds, one
  depth after the other, which the lookup and the method set share,
  and `members`, the fields or the interface that a type on the walk
  has under it.
- `lookup.rs` is the lookup of a field or method by name: `Lookup`,
  `lookup_field_or_method`, `lookup_any_case` (Go's lookup with
  `foldCase`, which a checker asks to say what a selector may have
  meant), `lookup_impl` (Go's `lookupFieldOrMethodImpl`, which finds
  the methods of a defined pointer type, as `missingMethod` asks) and,
  for the crate, `Wanted`, `find` and `member`. Go's
  `lookup.go` without its second half.
- `missing.rs` is `missing_method`, the method of an interface that a
  type does not have, and `Why`: the second half of Go's `lookup.go`.
  `Judge` is who says that a method found is the method wanted: a
  `Compare` asks for identical types, a `Unifier` unifies them.
- `selection.rs` is `Selection`, what `x.f` selects (a field, a
  method of a value, or a method of a type, which only a checker
  notes), with `lookup_selection` and `selection_string`: Go's
  `selection.go`.
- `methodset.rs` is `MethodSet` and `method_set`: Go's `methodset.go`,
  and `pointer_method_set`, the method set of a pointer to a type
  without a pointer type pushed into a store that is shared.
- `instance.rs` is `Instances`, what a store keeps about instances:
  what each was made from, the contexts that find one again, and
  `Need`, what a question needed that was not made yet, of an
  instance or of the constraint of a checker's type parameter
  (`Need::Bound`), and the stray: a need that no `settled` fulfilled
  (`begin`, `take_stray`). The first need of a question is the one
  that is kept, so things are made in Go's order. It also keeps the
  method that an instance waits for (`wait_for`, `take_awaited`)
  and which expansions run inside each other (`enter`, `runs`,
  `each_made_the_next`). `Checking` is what it knows of the
  checker that is at work: its context, where the instances that
  are made now are asked for, and what needs its cleanup.
- `typehash.rs` is the hash of an instance, by which a context finds
  it: Go's `instanceHash` and the hashing mode of its type writer.
- `subst.rs` is `Subst`, which puts types in place of type parameters
  and makes the new types: Go's `subst.go`. `Subst::for_call` is the
  substitution of a checker for a call, `rename_tparams` Go's
  `renameTParams` before a checker infers, and `substitute` one type
  with a map of type parameters to type arguments.
- `instantiate.rs` is `instantiate`, `instantiate_checked` with
  `Refused`, `new_context` and `instance_of`: Go's `Instantiate`
  without and with validation, `Checker.verify`, `Checker.instance`
  and the lookup and update of a `Context`.
- `implements.rs` is `implements`, `satisfies`, `assertable_to` and
  what the checker asks with a cause, `unmet` with `Unmet` and
  `assertion_lacks`: Go's `Implements`, `Satisfies`, `AssertableTo`,
  `Checker.implements` and `Checker.assertableTo`. `lacking` is Go's
  `hasAllMethods` for any `Judge`. `pointer_implements` is Go's
  `AssignableTo` of a pointer to a type to an interface, without the
  pointer type in a shared store: the methods of an addressable
  value (`missing::pointer_has`).
- `causes.rs` is `unmet_cause` and `missing_cause`, the texts of Go's
  errors for an `Unmet` and for a method that is missing.
- `commonunder.rs` is `common_under`, `common_under_if` and
  `NoCommon`: Go's `commonUnder`, the underlying type that all types
  of a type set share, without and with a condition that each must
  fit (`NoCommon::Unfit` names the first that does not).
- `unify.rs` is `Unifier` and `Mode`: Go's `unifier` with its `unify`
  and `nify`, which holds two types against each other to find what
  type parameters stand for.
- `unifyfaces.rs` is the half of it for interfaces: two that are to
  be the same, two of which one has the methods of the other, and an
  interface against a type that has its methods.
- `bindings.rs` is `Bindings`, what the type parameters of a unifier
  stand for and which of them share a type: Go's `handles`.
- `inside.rs` is what a walk over a type goes into: `any_inside` asks
  a question of each type that a type is made of, `type_args` is the
  type arguments of a defined type, `typ_of` the type of an object,
  and `is_leaf` says that a type has nothing inside for a walk or a
  substitution.
- `parameterized.rs` is `parameterized`, whether a type has one of a
  list of type parameters inside: Go's `isParameterized`. `Met` is
  the room of a walk, which one inference uses for all its walks.
  `is_parameterized` asks it once, for a checker's call result.
- `cycles.rs` is `kill_cycles`, which takes the type from a type
  parameter that stands for a type with itself inside: Go's
  `killCycles`.
- `infer.rs` is `infer` with `Call` and `Argument`: Go's
  `Checker.infer`, and of its work the parts that change a store.
- `inferunify.rs` is the part of it that reads a store: what a
  unifier finds from the arguments, the constraints and the untyped
  arguments.
- `uninferred.rs` is `Uninferred`, why nothing was inferred, with
  `Known` and `Wording` and the text of Go's error for each.
- `expand.rs` is `unpack`, which gives an instance its right-hand
  side, `expand`, which finds its underlying type from there, and
  `settled` and `fulfil`, which ask a question again after making
  what it needed: Go's `Named.unpack`, `expandRHS` and
  `resolveUnderlying`.
- `methods.rs` is the methods of a defined type: `num_methods` and
  `expand_method`, which makes a method of an instance, and for the
  crate `listed` and `search`, which read them for a question. Go's
  `Named.NumMethods`, `Named.Method` and `expandMethod`.
- `late.rs` is what a declaration of a checker gets late: a defined
  type or an alias made before its right-hand side is read
  (`declare_named`, `declare_alias`, `set_rhs`), what it stands for
  found on first asking and kept (`resolve_under`, `resolve_alias`),
  and `settle_declared`: Go's `unalias`, `Named.resolveUnderlying` and
  the `cleanup` of a declared type. And a type parameter made before
  its constraint is read (`declare_type_param`, `set_bound`), whose
  constraint becomes an interface when the type under it is first
  asked for (`settle_bound`, Go's `TypeParam.iface`).
- `exprstring.rs` is `expr_string` and `write_expr`, the text of an
  expression of `gosyntax` as an error of the checker shows it: Go's
  `exprstring.go`. `write_within` is `write_expr` with the depth of
  its list chosen, for the tests.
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

## Types that are declared late

The constructors (`new_named`, `new_alias`) make a type that knows
what it stands for. A checker cannot: `type T [2]*T` needs `T` before
its right-hand side is read. `declare_named` and `declare_alias` make
the type without one, and `set_rhs` gives it Go's `fromRHS`. `Named`
and `Alias` have `rhs` beside `underlying` and `actual`, each an
`Option`.

What such a type stands for is found when it is first asked for, from
the right-hand sides, and kept from then on, as Go's
`resolveUnderlying` and `unalias` do. That is state a caller can see:
Go's checker makes the right-hand side of a type that is inside itself
invalid later, and a type that was asked before stays what it was. So
the questions must be able to keep an answer through `&Store`. `Types`
has `Late` cells (each an `AtomicU32`) beside the tables, one for
each defined type and each alias up to the last one that
`declare_named` or `declare_alias` made: `under` and `actual` of
`late.rs` read the field first and then the cell (`under` answers
from the cell before it walks), and
`settle_declared` moves the cell into the field when the checker is
done. A type of a constructor never touches a cell, and a store in
which nothing is declared late has none, which a check of a package
without type declarations would otherwise pay for with four
allocations. `resolve_under` and `resolve_alias` ask for
nothing but the keeping, where Go's checker asks and a later
invalidation would otherwise show.

`under` gives every defined type on the way the same answer, as Go
does, in two walks: one to find the end and one to keep it.

Three questions have no answer in Go, and `Types::stick` notes each,
so `Types::stuck` says that Go would not have come back:

- what is under a defined type of a checker that has no right-hand
  side yet (Go's `assert` in `resolveUnderlying`; the cell of such a
  type says `AWAITED` from `declare_named` on),
- what is under an alias that is not read to its end (a nil
  dereference in Go). `identical` does not ask that: Go's `Unalias`
  gives nil for such an alias, two of them are identical and one is
  identical to nothing else,
- what is under names that lead back to themselves (Go never ends;
  the walk stops after as many steps as there are defined types).

Each answers None, and the caller goes on.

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

Go's writer has two modes more. The one that hashes a type for a
`Context` (`ctxt`, `tpSubscripts`, no parameter names) is
`typehash.rs`, which makes a number and no text. The other is how an
error message writes the two methods of "have" and "want":
`write_bare_signature` leaves the names of parameters out
(`Step::Param` writes a name only where names are written), and
without a qualifier it writes full paths and puts
` /* package path */ ` after the type of the first field that is not
exported, Go's `pkgInfo`. Only one field is marked, the outermost
first one, and `Mark` is the three states of that: none to mark, the
next one, and a field without a package, where Go panics.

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

A checker of source needs three more things. `new_interface` wants
the methods and the embedded types at once, but a method of an
interface as written can name the interface: the checker pushes an
empty interface and `fill_interface` completes it, with the methods
sorted as `new_interface` sorts them. Go's `computeInterfaceTypeSet`
reports errors when it has a checker: a method twice, an element that
is no interface before go1.18 (which it then leaves out), a union
whose set passes 100 terms. And the set can be asked for first in
the middle of any question. `Types::watch` is the `Watch` of the
store: the checker says with `read` whether it reads source and
whether its Go version has such elements, the computation notes each
`Found` in Go's order, and the checker takes the list before anything
else of it can be observed. With the watch off, which is how a store
starts, nothing is noted and no place of a method is kept.
`settle_type_set` computes a set that nobody asked for yet, which
Go's checker does for every interface type once the declarations are
checked. Go asks for the Go version only where the interface has
places for its elements: `Interface::places` marks the interfaces a
checker read from source, and one that `settle_bound` makes around a
constraint has none, so its element is never left out. A type set
that the type under a type parameter asks for first (`asked`, Go's
`TypeParam.iface`) is computed with the checker of the type parameter:
one that `rename_tparams` or `new_type_param` made has none
(`TypeParam::checked` false, Go's `NewTypeParam`), and nothing is
noted for its constraint. An embedded
constraint of another package than the one the watch reads, a
defined type whose set is no method set, is left out before go1.18
too (`Found::Constraint`, the first half of Go's
`isImportedConstraint`).

A question about the type under a type parameter of a checker whose
constraint is no interface yet answers nothing and notes
`Need::Bound`; `settled` settles the constraint and asks again
(`Compare::asked`). When the constraint is an interface the question
computes its type set, as Go's `iface` does, so that what is wrong
with it is found there.

`identical`, the type sets and `comparable` call themselves for each
type inside a type, as Go does. A type nested deeper than the stack
needs a thread with more room, as `gosyntax::parser` has for deep
sources. Two interfaces inside themselves are compared as Go does it,
by the pairs of interfaces the comparison is inside (`Pair` in
`identical.rs`). On any other type that `Types::set` put inside itself
without a defined type on the way, they do not return.

## Sizes

`Sizes` is the size of a word, the largest alignment and whether the
gc compiler lays the types out. `Sizes::of` is Go's `SizesFor` and
the only way to one besides `Sizes::DEFAULT`, the gc compiler on
amd64, which Go measures with when it is told nothing. So an alignment
is always 1, 2, 4 or 8, which Go's rounding asserts.

Go's `StdSizes` and `gcSizes` are two copies of three methods that
differ in two places: the gc compiler multiplies the size of an element
by the length of an array where the standard sizes round every element
but the last, and it gives the last field of a struct a byte at least
and rounds the struct up to its alignment. Here one walk measures a
type for both, and it finds the alignment and the size together: the
`Room` of a type. Either is `None` where Go panics for it, and Go can
panic for one and answer the other: the type of an untyped string
constant is aligned and has no size, and `[0]P` of a type parameter
`P` has the size 0 and no alignment.

Go's `Sizeof` of a struct measures every field in `Offsetsof`, then
the last field again, and the gc compiler then every field once more
for the alignment. Its time doubles with every struct in a last
field. Here every field is measured once.

A type that is not declared is measured from its 16 bytes. Only a
defined type or an alias is asked what it stands for.

## Fields and methods

A lookup and a method set go through a type the same way: the type
itself, then what it embeds, then what those embed, and a name that is
found at one depth hides the same name further down. `Walk` is that
way for both. A type that is met gets a place, a number in the order
of meeting, and keeps the place of the type that embeds it and the
index of the field. Go copies the list of indices for every embedded
type it meets. Here the list is made once, for what was found, by
going back from place to place. A `Path` holds five indices in its 24
bytes, so only a field behind more than four embedded fields
allocates. The root of a walk is not in the `Vec`, so a lookup that
ends in the type itself allocates nothing.

The walk goes into a defined type once. It keeps three of them without
memory of its own, as Go does, and the rest in a `Vec`. Two types that
are embedded at one depth and identical are one type that is marked
`multiples`, and anything found in it is a collision: Go's
`consolidateMultiples`. They are compared only when the walk goes down
to them, as in Go: a lookup that finds its name one depth above never
compares them, and comparing two interfaces computes their type sets,
which can report an error in a checker.

A walk that goes into each defined type once still has no end in
structs without a name that embed each other by the names of aliases
(`type U = struct{ A; *B }; type B = struct{ U }`). Go's checker
reports most such rings as a cycle, and its lookup never comes back
from the ones it misses. `Walk::descend` counts the depths. A way of
more types than the store has holds one of them twice, and below the
second time only types without a name are new, so a walk twice as
deep as the store has types is in such a ring: it ends, nothing is
found, and the types are noted as stuck (`Types::stick`). An ordinary
walk pays one count and one comparison for a depth.

`Wanted` is the name that is looked for. The store is asked for its
`Name` once, and a field or a method is then compared by that number.
The texts are compared only where case does not count, which is how
the checker finds what to suggest for a name written in the wrong
case, with `gounicode::equal_fold` as Go's `strings.EqualFold`.

`Lookup` has the four things that Go's three results can say: found,
two of that name at one depth (with the way to the second, as in Go),
a method that needs a pointer, nothing. `missing_method` says which
method of an interface a type lacks and `Why`, the states of Go's
`missingMethod` that the checker makes its message from.

A method set is gathered in a `Table`: every id that is met gets a
place through `Ids::place` and one state there. What an id names is
decided at the first depth that has it: a method, or nothing where the
depth has a field of the id, a second method, a method of a type that
is embedded twice, or a method that needs a pointer the walk did not
pass. An id of a depth above is left alone. Go makes two maps for each
depth, of methods and of fields, and joins them into the set when the
depth ends, which comes to the same. The first table here kept the
depths of the last method and field for each id, and the deliberate
breaks showed that nothing depended on them. The selections are sorted
by the texts of their ids at the end, as Go sorts them, and `by_id`
compares the two names alone where both ids have one path, which they
have unless unexported methods of two packages are in one set.

`Walk::enter` tells defined types apart by their id, and an instance
also by `identical`: two instances of one generic type with identical
arguments are one type to Go and can be two ids here, when two
contexts made them. Only an instance pays for the comparison. Two
generic types of two packages that embed each other need it to end
the walk, because each instance on the way is a new type.

## Instances

An instance is a type of the store like any other, and `instantiate`
is Go's `Instantiate` without validation, which needs `implements`.

- An instance of a defined type is a `Named` with the object of the
  generic type, no underlying type and an `Instance` in
  `store.instances`: the generic type, the type arguments, a context
  and whether it failed. Its type parameters are those of the generic
  type, which `type_params` reads.
- An instance of an alias is made whole, because Go substitutes the
  right-hand side at once. A checker counts the type arguments of
  an alias itself, after `hashes` has written the hash of the
  instance as Go does first, which panics on an alias that is not
  read to its end.
- An instance of a function type is the function type with the
  arguments in place and without type parameters.

Go gives an instance of a defined type its underlying type when that
is first asked for, behind a lock. A question here reads a store it
cannot change. `Compare::under` therefore notes an instance without an
underlying type as wanted, in one atomic number of the store, and
answers as for a type without one. `settled` takes a store that can
be changed, asks the question, and for as long as the question left an
instance wanted it calls `expand` and asks again. Its answer is Go's.
An answer that is read without `settled` is Go's when
`store.instances.pending()` is none afterwards. A type set that is
computed while an instance is wanted is not kept.

`settled` costs a question that needs nothing two loads and a store:
`Instances::begin` clears the need and says whether a stale one was
there, the question runs once, and `fulfil`, which is cold and out
of line, is only reached when `wants` says that something is
needed. A checker asks most questions about basic types and about
defined types that were asked about before, so `identical_at_once`,
the kept answer in `late::under` and the kept set in `type_set`
answer before any `Compare` is made. Measured on the checker's
older benchmark cases, the questions through `settled` cost between
1.8% fewer and 1.3% more instructions than the plain questions
before instances.

`expand` substitutes the type arguments in the underlying type of the
generic type, gives the methods of an interface that have the generic
type for a receiver the instance instead, and follows aliases and
defined types to a type that is neither. An instance that Go panics
for is marked `failed`, is not tried again, and makes every question
that reads it fail, which `Compare::broken` says.

A checker makes its instances while the generic types are still
being declared, so Go's two steps are two here: `unpack` substitutes
the type arguments in the right-hand side of the generic type (the
`rhs` of a late-declared one, the underlying type of any other) and
gives the instance that right-hand side, and the underlying type is
found from the right-hand sides when it is asked (`resolved`), with
every instance on the way unpacked and every defined type on the way
keeping the answer. An expansion deeper than `DEEPEST` stops and is
noted (`take_deep`): this crate follows no deeper. Where every
instance on the way was made by the expansion around it
(`each_made_the_next`), each with larger type arguments, Go goes on
for longer than anyone waits before its stack overflows, and the
types are stuck; expansions that go into type arguments, which were
made before, end. Three more ways never come back in Go and stick:
an instance that is unpacked while it is being unpacked, where Go
waits for its own lock (`runs`); a way of right-hand sides that
meets a second instance of one generic type with the same
right-hand side, which goes on to ever new instances (`source` in
`resolved`); and a method that a checker's instance cannot make,
where Go panics.

A method of an instance is made from the method of its generic
type, and a checker may not have read the declaration of that one
yet. Go's `expandMethod` reads it right there. `expand_method`
leaves the place of the method open and notes the method
(`wait_for`), `fulfil` ends the asking, and the checker takes the
method (`take_awaited`), reads its declaration and asks again. A
method that is awaited and never taken is a stray. Without a live
checker a method that has no type fails, as Go panics.

`Instances::check` notes that a checker is at work and `checked`
that it is done (`Checking`). What is made meanwhile is made for the
checker, as Go's types have a `check`: an instance is `live`, an
interface that a substitution makes is `live` too and its type set
tells the checker what it finds, and both are noted for the cleanup
in the order they are made (`needs_cleanup`, `cleaner`: Go's
`cleaners`). An instance remembers where it was asked for
(`Instance::pos`, said with `Instances::at`), which is where a
cycle through it is reported. Once the checker has let an instance
go (`live` false), expanding it makes what it makes without the
checker (`Instances::work`): no cleanup, no report, and an interface
that is made then has places only if it was copied from one that
has (`place_as`, `written`).

A type set that is computed inside another is kept in its cell at
once, and the `Watch` notes the interface as held (`leave`). When the
outermost computation ends whole, the held sets stay. When it needed
an instance that was not expanded, what was found since it began is
forgotten, and `settled` empties the cells of the held sets before
it asks again (`Types::forget_held`), so the computation runs again
after the expansion and finds the same things once. Nothing is
cloned on the way: a set inside another is borrowed from its cell.

`verify` is Go's `Checker.verify` for the type arguments of an
instance: each constraint with the arguments in place, then
`implements::check` with `Rule::constraint(early)`. `early` is a
checker in a file before go1.20, where a type that is comparable
only by the newer rule does not satisfy `comparable`
(`Unmet::Later`, `T to satisfy comparable requires go1.20 or
later`).

`Subst` is Go's `subster`. It returns the id it was given when nothing
in a type changed, as Go returns the same pointer, and `changed` is
Go's `substList`. A copy of a field, parameter or method remembers
the object it was copied from. A function type with type parameters of
its own that are not the ones replaced gets new ones.

A `CtxId` is Go's `*Context`. All contexts of a store share one table,
from a context and a hash to the instances that the context knows for
it, in the order they came. `instance` is Go's `Checker.instance`: it
asks the context of the instance that is being expanded and then the
one it was given for an entry with identical type arguments and an
identical generic type, makes the instance when neither has one, and
then lets both know it, the given one first. A context that knows an
identical instance by then answers with that one. A new instance of a
defined type takes the context of the one being expanded when both
generic types are declared in one package, as in Go, which is how a
type that is inside itself comes back to one type.

Go finds an instance by a text that its type writer makes in a mode of
its own. `instance_hash` hashes the same pieces into 64 bits with
`Mix` and writes no text. An entry is taken only when it is
identical, so two instances with one hash cost a comparison and are
never mistaken. What decides is which identical types Go writes
differently, because those are two instances to a context: the name of
an alias, `byte` beside `uint8`, the order of the terms of a union, an
implicit interface with a method beside the explicit one. Only a
tuple writes how many items it has, the rest is told apart by the
kind of type that follows. There is no hash where Go panics: a type
inside itself, a part without a type, a function type with type
parameters inside another.

Expansions run inside each other, one for each instance that the one
before needs, and `DEEPEST` stops them at 100 so that a type whose
expansion never ends does not run out of stack.

## Methods of instances

Go makes a method of an instance when `Named.Method` first asks for
it, and so does `expand_method`. The method is the one that the
generic type declares, with the type arguments in place of the type
parameters of its receiver, and with the instance or a pointer to it
for a receiver: Go's `expandMethod`. It is always a new object that
remembers the declared one. `num_methods` is the number of methods of
the generic type.

The list of methods of an instance is empty until one is made. Then
it has a place for each method of the generic type. A place holds the
object of the type's name while its method is not made, and the
declared method where Go panics making it. Neither can be a method of
the instance, so three states fit one `ObjId` and a `Named` stays as
large as it was.

A question cannot make a method. `methods::listed` and
`methods::search` give it the declared method for one that is not
made, and note what is wanted in the atomic number that also holds a
wanted instance. `fulfil` makes what was wanted, and `settled` asks
until nothing is. A lookup wants the one method it finds
(`Need::Method`), as Go's `lookupMethod` makes one, so an instance
whose methods are never selected makes none. A method set wants all
methods of an instance (`Need::Methods`), as Go's asks for each, so
it is asked once more for each instance in it, the first time only.
The first need of a question is the one that is kept, so that
things are made in the order Go makes them.

A defined type that is no instance takes the short way in both: its
list is read as it is, after one test of `inst`. `as_defined` reads
the type once and hands out the `Named` where it is kept. An instance
that has made all its methods has them in its own list, which
`listed` hands out as it is.

If the generic type gets a method after an instance made all of its
own, the instance keeps those and Go panics for the new one. After an
instance made only some, Go panics for each. The places say both: a
list that is shorter than the generic type's and all made, or a list
of the declared methods, which mark failure.

## What implements what

`implements::check` is Go's `Checker.implements`, in its order,
because the order decides the cause: something invalid implements
anything, what is no interface is implemented by nothing, the
interface of every type by everything, an interface without types
implements every interface, then the methods, then the terms, then
`comparable`. Its answer is `Unmet`, six reasons that are a few
words each, so a question that only wants yes or no allocates
nothing. `unmet_cause` makes Go's text for one when a diagnostic is
written, and `missing_cause` the part in parentheses for a method.
`Implements` and `Satisfies` are that question after two tests of
their own, and `AssertableTo` is the question the other way round.
The checker asks its type assertions through `assertion_lacks`,
Go's older `Checker.assertableTo`, which only looks at methods.

The texts follow the qualifier they are given, as Go's follow the
checker's. Two things are written with full paths whatever it is:
the terms after "missing in", which Go prints with their own
`String`, and the methods of "have" and "want" when their texts are
the same without packages.

`common_under` goes through the terms of the type set of a type
parameter, or the type itself for another type. `NoCommon` keeps the
two types that differ, and `text` is Go's error.

`instantiate_checked` counts the type arguments, then puts them in
place in the constraint of each type parameter and asks `check`
whether the argument satisfies it, through `settled`, because the
constraint with the arguments in place can be a new instance. The
first argument that does not is the answer, as `Refused::Argument`
with what `unmet_cause` needs for Go's text.

## Unification

A `Unifier` is made for the type parameters to find types for, with
the types that some have already, and is then asked pair after pair
with `unify(x, y, mode)`. It keeps what it found between the
questions. `at` reads what a type parameter stands for, `joined`
whether two share one type, and `unknowns` how many have none. A
type is an `Option<TypeId>`, because Go's unifier is handed nil types
and answers for them.

`nify` is Go's `nify`, case by case in its order: the defined type
goes second, a type that is written out meets the underlying type of
a defined one when the mode is inexact, then the type parameters of
the unifier (two are joined, one with a type meets it, one without
takes the other type), then interfaces when they are inferred from,
then a type parameter that is not bound through the underlying type
its type set shares, then kind against kind. `Mode` is Go's two bits,
`assign` and `exact`, as four values, and `inside` is the mode of
what a type is made of, where a function type gives its parameters
`exact` in an assignment.

It reads the store through a `Compare`, as every question does, so
an instance that is not made is noted and the question fails. On a
store with instances make the unifier and ask all its pairs inside
`settled`, so that all of it is asked again once the instance is
there: what a unifier found is not kept across a question that
failed. Where Go panics the `Compare` fails and `broken` says so.

`Bindings` is a list of the type parameters, each with the place
whose type it shares. Joining two points one at the other's place,
for each that pointed at the first. That is a walk over the list,
which has as many entries as a function has type parameters.

Two interfaces that are to be the same keep the pair they are, as
the comparer does, so an interface inside itself ends. Two that are
held loosely have one walk over both lists of methods, which are
sorted by id: the methods of the one with fewer are found in order
among those of the other.

## Inference

`infer` takes a `Call`: the type parameters, the type arguments that
are given for the first of them, the types of the parameters and the
arguments, each a type and an `ArgumentKind`. The answer is one type
for each type parameter, or an `Uninferred`, or `None` where Go
panics. Go reports an error through its checker. Here the reason is
data, and `Uninferred::text` writes Go's message from it and a
`Wording`: the qualifier, the type parameters, and what only a
caller has, the expression of the argument or the position where a
type parameter is declared.

Go infers in one function that substitutes and unifies in turn. A
unifier here reads a store that it cannot change, so `infer` has
three parts.

1. `Work::written` writes the type arguments that are given into the
   types of the parameters, with a `Subst`, and hands back the list
   it got where nothing changes.
2. `inferunify::unified` runs inside `settled`, so all of it is asked
   again when an instance was wanted. It unifies each typed argument
   with its parameter where one of the two has a type parameter
   inside, then holds each type parameter against its constraint
   until no more is found (the one type of a constraint is taken, a
   shared underlying type is unified with, and the methods of a
   constraint are unified with those of the type through `lacking`),
   then gives the type parameters that still have no type the default
   type of their untyped arguments.
3. `kill_cycles` drops what is inside itself, `Work::simplified` puts
   the types that were found into each other until nothing changes,
   and `Work::complete` asks that each type parameter has a type
   without a type parameter inside.

Each substitution is `Subst::for_call`, which is what Go's checker
does with the map of a call. The map has every type parameter of the
call, for itself where it has no type, so a type is walked also when
nothing is known: the walk panics for what has no type and makes the
invalid type of a generic type without type arguments. A generic
function type whose own type parameters are those of the call keeps
them, because Go takes one that is in the map for the function that
is being instantiated. The pairs are a list only when a type is
known, and the type parameters go along as a slice. And an interface
that the substitution makes gets its type set when it is asked for,
not at once: a checker computes it later, so an interface that
embeds a type parameter is no failure in the text of a mismatch.

One inference of `[]P` from `[]int` runs 3,485 instructions and
makes 5 allocations. It made 16 and ran 6,181 when each walk and
each substitution had lists of its own. `Work` now has one `Met` for
its walks, one `Subst` writes all parameters and one each round,
and types without anything inside (`is_leaf`: a basic type, a
defined type that is neither generic nor an instance) are neither
walked nor simplified.

A reason is made where the unifier stops (`Stopped`) and finished
outside it, because the type of a parameter "with what is known in
place" is a substitution: `Known` is nothing, unchanged or that type,
which are Go's three wordings of a mismatch.

`Qualifier::Name` writes the name of a package and nothing for one
package, which is how the checker writes the types in its errors. It
writes the path in quotes instead where another package of that name
and another path is among that one package and the packages it
imports, directly or not, as the qualifier of Go's checker does
(`shared` in `typestring.rs`, asked for each name that is written:
errors are few).

## The text of an expression

`write_expr` is Go's `WriteExpr` for a tree of `gosyntax`: the source
without its blanks and comments, with a function literal as its type
and the word `literal`, and a composite literal as its type and
`{…}`. It is the first piece of the checker, which names the
expression in most of its errors. A tree has no texts, so the source
goes along. No expression at all is `(ast: <nil>)`, which is also the
type of a composite literal that has none and of `x.(type)`.

Each kind of expression says its pieces in their order: a text, a
name, an expression, a signature, a field. Down to 160 expressions
deep (`DEEP`) a piece is written when it is said, by the writer
calling itself, as Go's does. A source can be nested 100,000 deep, so
from there on the pieces wait in a list: `unwind` takes the last one,
lets it say its pieces, and turns those around so that the first is
taken next. A text or a name that is said before anything of its
piece waits is still written at once. One function for each kind
serves both ways, and `write_within` lets a test put the list at
depth 0, so that every recorded source is written both ways.

The writer makes Go's bytes, and `expr_string` turns them into a
text once, at the end. A name is copied from the source without a
look at its bytes. The first version made a text of each name and
each literal, which was a quarter of its time.

The first version also kept everything in the list, as the writer of
a type does, and was slower than Go for all but a name: seven
allocations and 4,414 instructions for a call with four arguments,
where it is one allocation and 1,894 now. `sub` is `emit` written
out for an expression, which is a twentieth fewer instructions. A
slot that kept the first waiting expression out of the list made the
deep texts 6 in 100 faster and all others 6 in 100 slower, so it is
not there.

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
- `alignof`, `sizeof` and `offsetsof` are `None` where Go panics: for
  a type parameter, a union, the type of an untyped constant, a field
  without a type. There is no `Sizes` with other numbers than Go's
  tables have, where Go lets a caller fill in a `StdSizes`.
- A defined type that is inside itself without a pointer on the way
  has no size. Go's checker reports it before it measures, and
  `Sizeof` does not return for it, here as in Go.
- Where Go panics in a lookup, the lookup here leaves the part out
  and answers: an embedded field without a type has no fields and no
  methods, and a field that is found needs no type. The recorded
  answers are compared through `Compare::broken`. `missing_method`
  asked with something that is no interface finds nothing missing.
- A `Selection` has no `Type()`, which makes a function type and so
  needs a store that can be written, and there is no selection of a
  method expression (`T.m`), which only the checker makes.
  `MethodSet` has no `String()`.
- A channel direction has three values. Go's is an int and prints a
  fourth value as a channel without a text.
- A type inside a type is never nil, except where the field is an
  `Option`: the type of an object, a constraint, the parts of a
  signature.
- `Scope` has no comment and no `WriteTo`; `Package` has no cgo flag;
  an object is never lazy; `Builtin` has names only.
- `under` of a type parameter does not make an implicit interface. The
  constructors wrap the constraint when they bind it, as Go does later.
- An interface has no flag for being complete: nothing reads one.
- Where Go's checker panics or never ends on a type that is still
  being declared, a question here answers None and the store is stuck
  (see "Types that are declared late").
- Two objects of one id are found by comparing numbers (`ids.rs`). The
  texts of the ids are compared only when a name has a dot, which is
  the one way two different names can make one id.
- An instance of a defined type has the object of its generic type.
  Go makes a new `TypeName` for each, with the same name and package.
- An instance of an alias, or the underlying type of an instance,
  that is read under a substitution is what it was expanded to, read
  under that substitution. Go makes a new instance with the
  substituted type arguments, which is identical to that.
- Expanding substitutes in the underlying type of the generic type.
  Go substitutes in the right-hand side of its declaration, which is
  not kept here.
- Expansions go 100 deep and Go's as deep as its stack: `G[G[..int]]`
  with 101 times `G`, where `G[P any]` is declared as `P`, has no
  underlying type here. A type that expands without end ends Go's
  process.
- An instance that failed stays failed. Go's is left half expanded
  after the panic and may answer the next question. The same holds
  for a method that cannot be made, and for an interface whose type
  set Go panics for, which Go leaves with the set of every type. The
  recorder runs a program again after a panic, so that every question
  is asked of types as they were made.
- `expand_method` expands the instance first. Go only unpacks it,
  and gives it its underlying type when that is asked for. Nothing
  tells the two apart, because the expansion fails where a later
  question would.
- `selection_string` is `None` for a method without a function type
  or without a receiver, where Go panics.
- An instance keeps its context after it is expanded. Go drops it,
  which nothing can observe.
- Go panics when it compares two generic function types of which one
  has a type parameter without a constraint, also inside the type
  arguments of two instances. The recorder leaves those out, as it
  does outside instances.
- `implements`, `satisfies` and `assertable_to` take any type where
  Go's take an `*Interface`. What is no interface is implemented by
  nothing and can be asserted to nothing.
- A cause is `None` where Go panics making the text, and the
  question itself still answers: Go's functions without a cause do
  too. `assertion_lacks` asked of what is no interface lacks nothing,
  where the checker's function panics.
- The message of Go 1.20 for a type that is comparable only as the
  specification has it since then needs the Go version of a checker
  and is not here, nor is the condition that `commonUnder` takes for
  each type.
- `lacking` always asks for a missing method as of a type. Go asks a
  type assertion as of a value in an interface, which differs only
  for an interface, and those are answered before.
- Go gives type parameters the default types of their untyped
  arguments in the order of a map. Two type parameters that were
  unified with each other share one type, so with untyped arguments
  of two kinds Go infers one kind or the other from run to run. Here
  the type parameter whose first untyped argument comes later wins.
  The recorder leaves those out, and `tests/inferred.rs` has them.
- `infer` takes a type for every parameter and argument. Go panics
  for a nil type there.
- A function type that the simplification wrote anew loses its own
  type parameters at once. Go takes them only when no type parameter
  of the call is left inside. The type in between is written anew in
  a later round or is no answer, and nothing reads its type
  parameters.
- An argument is an `ArgumentKind`, not an operand: inference asks
  only whether it is invalid and whether an untyped nil is a value.
- `expr_string` gives a `String`: a literal with bytes that are no
  UTF-8 has U+FFFD for each of them, where Go's text has the bytes.
  That is what gopls sends, because Go's JSON encoder does the same
  to the message of a diagnostic. `write_expr` appends Go's bytes to
  a `Vec<u8>`, where Go's `WriteExpr` has a `bytes.Buffer`.
- `infer` does not write the error. `Uninferred::text` gets the
  expression of the argument and the position of the type parameter
  as text from the caller.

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
  type met a second time is comparable where it is. A checker meets
  a struct that holds itself before it refuses it, and
  `incomparable_field` passes the struct by like Go: of `type T
  struct { a T; f func() }` it names `func()`.
- `has_nil` and `all_basic` take the underlying type of a term only
  where the term has no tilde.
- A defined type over a pointer has the fields of what the pointer
  points to and no methods, and a pointer to an interface has no
  methods either.
- The name `_` is never found, and a lookup where case does not count
  ignores the package of an unexported name too.
- The parser gives a slice expression its third index or a bad
  expression in its place, so `Slice3` and a third index come
  together, and a name never has a byte that is no UTF-8, because the
  scanner takes no such byte for a letter.
- `MissingMethod` does not look at the type when the interface has no
  methods: a type parameter without a constraint, which it otherwise
  panics for, then lacks nothing.
- `Instantiate` of a defined type does not count the type arguments
  unless it validates. With the wrong number the instance has the
  invalid type under it.
- Two instances are identical when their generic types have one
  object and their arguments are identical, and the arguments are
  compared with their tags whatever the comparison around them
  ignores. `isGeneric` is false for an instance of an alias.
- A context tells generic types apart by what they are, not by how
  they are written: two generic aliases of one name, or two identical
  generic function types, give two instances for the same arguments.
- Unexported fields of two packages are written the same, so one text
  can stand for several instances that are not identical.
- Go asserts that no function type with type parameters is inside
  another while it hashes, also inside the type arguments of an
  instance and when a type argument gets there during an expansion.
- A type parameter of a function type that is used outside that
  function type is not replaced by the new one the function type gets.
- Go panics for the type set of an interface that embeds a type
  parameter, or an alias of one, the first time it is asked for, and
  leaves the interface with the set of every type. Here the kept set
  stays broken, also on the second pass of `settled`, which is what
  Go answers for the types made anew.
- `NumMethods` of an instance counts the methods of what it was made
  from as they are kept. An instance of an instance is made from an
  instance, whose list is empty until a method of it was asked for,
  so it has no methods before that. `lookupMethod` reads that list
  too, and panics for a place that is not made.
- `expandMethod` puts the type arguments in only when they are as
  many as the type parameters of the receiver. With another number,
  or a receiver without type parameters, the method keeps its types
  and still gets the instance for a receiver. It panics for a method
  without a function type or without a receiver.
- `AddMethod` asserts that the type is no instance.
- `SelectionString` panics for a method without a receiver.
- A defined type without an underlying type is not the invalid type:
  `implements` goes on with it and finds a method missing, and it has
  no shared underlying type.
- The interface of every type is not asked what implements it, so a
  type whose type set Go panics for implements it.
- A struct, or a pointer to one, that embeds the invalid type at any
  depth lacks no method.
- A term with a tilde stays in a type set only for a type that is its
  own underlying type. `~N` of a defined type takes no type, so a
  type parameter over it has no specific type.
- `Instantiate` counts the type arguments only when it validates, and
  writes the generic type with its type parameters in that error.
- With a cause Go panics where it does not without: the text of a
  type without an underlying type that is no interface, and the
  package of a field without one.
- The unifier panics more than 50 types deep, for a union, for a
  type parameter that is to take no type, and where it asks no type
  for its interface. It counts a level for each call, also the ones
  that end at once because the two types are one, but tests the
  depth after that, so two types that are one never panic. The
  parameters of a function type count one level for the tuple.
- With interfaces inferred from, the unifier looks up each method of
  the interface in the other type as a value without an address, so
  a method of the pointer is not found. A method that is found must
  be a function with a type (the checker declares it there and
  asserts that) and without type parameters of its own.
- When Go's unifier meets two interfaces loosely, it looks for the
  pair among the interfaces it is inside. It is inside none there:
  only interfaces that are to be the same are kept, everything
  inside those is to be the same too, and the one loose step inside,
  the underlying type that the type set of a type parameter shares,
  is no interface. `loosely` takes no pair.
- No type against a defined type without an underlying type unifies
  loosely when interfaces are not inferred from: both are nil then.
  A type that is written out is, for Go, any type that is not
  defined and no type parameter, which no type is too.
- A type parameter that is listed twice for a unifier is the later
  one, with its type.
- Inference panics for no type parameter, more type arguments than
  type parameters, and arguments that are not as many as the
  parameters. With every type argument given it answers before it
  looks at an argument, and an invalid argument ends it without an
  error before anything is unified.
- An argument is unified with its parameter only when one of the two
  has a type parameter inside. A parameter whose type parameters all
  got their types from the type arguments is therefore not looked at,
  whatever the argument is.
- An untyped argument counts only for a parameter that is a type
  parameter itself, and an untyped nil only as a value. The default
  type of an untyped nil is untyped, which Go asserts it is not.
- `isParameterized` looks at the type arguments of a defined type
  and not under it, at the parameters and results of a function type
  and not at its own type parameters, and at an interface through its
  type set: any method, or every term. It panics for a union and for
  no type.
- `killCycles` panics for a tuple and for no type. Only a type
  parameter of the call loses its type, and one that is listed twice
  loses it at its first place.
- A generic function type that the simplification wrote anew and
  that has no type parameter of the call inside loses its own type
  parameters. The type of the argument it came from keeps them.
- The substitution of a call has every type parameter in its map, so
  it walks each parameter type also when no type argument is given.
  It takes a generic function type for the one being instantiated
  when the first of its own type parameters is in the map, and gives
  other generic function types new type parameters, which panics for
  one without a constraint.
- With a checker a substitution leaves the type set of an interface
  it makes for later. Without one it computes the set at once, which
  panics for an interface that embeds a type parameter.
- The checker declares a method that has no type yet when it looks
  for a missing method, and asserts that there is a declaration. A
  method without a type inside a constraint is a panic for that
  reason.
- `NewSignatureType` panics when a type parameter is the type
  parameter of two function types.

## Not here yet

The checker, but for the text of an expression. Go's `sizes_test.go`
checks sources and is ported with the checker. The comparer's
`ignoreInvalids` mode is set nowhere in `go/types` and is left out.
