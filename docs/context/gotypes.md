---
name: Go type representation (gotypes)
description: Read before using or changing gotypes, or building type sets, lookup or the checker on it
---

Thread "Build Go constants and checker types", 2026-12-08. `crates/gotypes` is PR 58 (merged, main 7ed6b46; the lead thread was told). The crate's `CLAUDE.md` (checking, benchmark table, break tally) and `src/CLAUDE.md` (design, differences from Go, what is not here) hold most of it. Only what they do not say is here.

Use:
- `Store::new()` makes the universe too (2.3 microseconds). Ids are 4 bytes, `Option<Id>` too. `Basic::Int.id()` is fixed. `store.types.push(Type::Slice(elem))` for plain types; `new_struct`, `new_signature`, `new_interface`, `new_named`, `new_alias`, `new_type_param` and the setters return `None` or `false` where Go panics.
- `Object::var(kind, pos, pkg, name).of(Some(typ))`, `store.objects.push`, `insert(store, scope, obj)`, `lookup_parent(store, scope, name, pos)`, `store.names.intern(text)`.
- `type_string(store, Some(typ), Qualifier::Path)`, `object_string`.
- A Go position number n is `Pos::NONE.plus(n)` (`Pos::at(offset)` is offset + 1).

Go facts, each with records:
- The default type writer writes no package note. `ObjectString` of `byte` is `type byte`. An object gets its package prefix only when the scope of its package holds it under its name; a function always.
- `NewTypeParam` with a constraint computes a type set and panics for a bad one: the recorder drops those records (`unported`) until type sets are ported. A type parameter bound twice panics. A variadic last parameter must be a slice or a string; a defined slice type prints as `S...`.
- `NewStruct` compares `Id` texts: no package and the empty path are both `_`, two packages with one path are one, an exported name is the same in every package.
- `Scope.Insert` treats `_` like any name. A scope under the universe is not listed as its child. `AddMethod` takes a method of another package with the same path.
- A nil `*Package` has the universe as scope, and `MarkImplicit` on `NewInterfaceType(nil, nil)` changes Go's one empty interface: the recorder guards both so Go's globals stay clean.

Lessons:
- 562,751 agreeing records did not show a name table whose hash crowded similar names (FNV shifted right, then a multiply folded by 32 bits: upper input bits never reach the low output bits). The first benchmark run did. Use both halves of the 128-bit product (`carrying_mul`) and test how many places names start at.
- The break run flagged fields that are only written. They were removed, not tested: `from_rhs` of `Named`, `complete` of `Interface`, the optional `actual` of `Alias`. The checker brings back what a not yet resolved declaration needs.
- A defensive path for an id of another store is tested by copying a node from a bigger store into a new one.
- The recorder is deterministic and takes 5 seconds for 300,000 programs.
- `/tmp/breaks/run.py` now takes a comma list of file names as third argument and appends to its log (lost with the container).

Identity, type sets and the predicates are PR 61: see gotypes-identity.md. Since then `unported` is gone from the recorder, a variadic type parameter is taken as Go takes it, and `new_interface`/`new_type_param` return `Option`. Next slices are listed there.
