---
name: gotypes identity, type sets and predicates
description: Read before using identical, comparable or type sets of gotypes, or building lookup or generics on them
---

Thread "Build Go constants and checker types", 2026-12-08. PR 61 on `crates/gotypes` (merged, main 64a77a6; the lead thread was told). The crate's `CLAUDE.md` and `src/CLAUDE.md` hold the design, the Go facts, the benchmark table and the break tally. Only what they do not say is here.

Use:
- `identical(store, x, y)`, `identical_ignore_tags`, `comparable(store, typ)`, `has_nil`, `default_type`, `max_type`, `is_basic(store, typ, Info)`, `all_basic`, `is_generic`, `is_type_param`, `is_interface`, `type_set(store, interface) -> Option<&TypeSet>` (computed once, kept), `same_id`, `same_pkg`. All take `&Store`.
- Inside the crate a question is asked through `Compare::new(store)` and `In { typ, env }`: `cx.under(at)`, `cx.open(at)` (Unalias), `cx.interface_set(iface, env)`, `identical::same(cx, Some(x), Some(y))`, `predicates::comparable_type`. `Compare` is not exported (`unnameable_types`).
- `new_interface` and `new_type_param` return `Option`, `set_constraint` returns `bool`.
- `store.names.is_exported(name)` and `has_dot(name)` are kept beside each name.

Recorder: needs `go run -ldflags=-checklinkname=0 .` because `sets.go` reaches unexported go/types functions by `//go:linkname`. Records `set <program>` and `same <program>`; `-run "same basic:2 basic:3"` prints one answer. It skips a `same` where Go panics inside `(*subster)`.

Go facts found by recording (each has a record or a note in `src/CLAUDE.md`):
- `subst` gives a nested generic function type new type parameters; leaves a non-generic alias or defined type alone; makes an uninstantiated generic one `Typ[Invalid]`.
- `Identical` is asymmetric when the second type names a type parameter of the first as a free type.
- `termlist.norm` is not idempotent. A union over 100 terms is ignored by the interface that embeds it and is the union of no type by itself.
- After a panic in `computeInterfaceTypeSet` Go's interface keeps the set of every type (`tset` is assigned before the work).
- `hasNil` of a type parameter guards a term whose underlying type is nil; `Comparable` does not guard a struct field without a type.

Lessons:
- A helper written beside an old one (`Compare::under` next to `under::under`) passed the duplicate check. The break run showed it: the new one had an untested branch that the old one's records covered. Make the old one call the new one.
- A surviving break often means the line is not needed: 6 things were deleted after the first run (see the tally in the crate's `CLAUDE.md`).
- A refactor that shares code can cost speed elsewhere: sharing the id check made `struct/make` 20% slower until names kept `is_exported`. Run the whole benchmark against a build of main (`git worktree add /tmp/base-wt HEAD`, `CARGO_TARGET_DIR=/tmp/base-target`), not only the new cases.
- Callgrind showed that testing `x == y` before calling a big recursive function matters more than what the function does first: its prologue is 20 instructions.
- 100- and 101-term unions compared with themselves proved nothing; the `set` record of each and the pair of both did.

Next slices, in order: sizes, method sets and lookup of fields and methods, then generics (substitution that makes types, instances, unification, core types). Instances need the hashing mode of the type writer.
