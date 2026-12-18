---
name: gotypes lookup, method sets and missing methods
description: Read before using lookup, selections or method sets of gotypes, or building generics on them
---

Thread "Build Go constants and checker types", 2026-12-08. PR 66 (merged, main f8b7858; the lead thread was told), the slice after sizes on `crates/gotypes`: Go's lookup.go, methodset.go, selection.go. The crate's `CLAUDE.md` (numbers, break tally) and `src/CLAUDE.md` ("Fields and methods") hold the design. Only what they do not say is here.

Use:
- `lookup_field_or_method(store, typ, addressable, (pkg, name)) -> Lookup` (`Found { obj, index: Path, indirect }`, `Ambiguous(Path)`, `NeedsPointer`, `Missing`), `lookup_selection(..) -> Option<Selection>`, `selection_string`, `method_set(store, typ) -> MethodSet` (`selections()`, `lookup(store, pkg, name)`), `missing_method(store, v, iface, fixed) -> Option<Missing>` (`why: Why`, `wrong_type()`). `Path::as_slice()` is Go's index list.
- Inside the crate, for a question that is being asked: `lookup::member(cx, typ, addressable, &Wanted::new(store, pkg, text, fold))`, `lookup::find` (Go's `lookupFieldOrMethodImpl`), `methodset::methods_of(cx, typ)`, `missing::missing(cx, v, iface, fixed)`. `fold` is Go's `foldCase`.
- Not built: `MethodExpr` selections, `Selection.Type()`, `MethodSet.String()`, the checker's text for a missing method, `implements`/`AssertableTo`/`Satisfies` (come with generics).
- `gounicode::equal_fold` is Go's `strings.EqualFold`.

Recorder and gate:
- Records `look`, `mset`, `missing` come from `tools/gofixtures/members.go` with their own random stream. `-gate types > src/tests/recorded.tsv` and `-gate members > src/tests/members.tsv` are one run in two files, because clippy's `large_include_file` refuses a file over 1,000,000 bytes in `include_bytes!`. The next record kinds should go to a file of their own too.
- The recorder reaches `(*Checker).missingMethod` by `//go:linkname` (file needs `import _ "unsafe"`). Go's `NewNamed` panics over a defined type and `AddMethod` asserts the method's package.
- The benchmark example is the directory `examples/bench/` (main.rs, sizes.rs, members.rs), and the Go twin has `members.go`.

Lessons:
- A small `Copy` struct returned by value right after its fields were written one by one cost 10 ns per lookup with the same instruction count (store forwarding). Callgrind cannot see it: compare times against a build of the code before too. Returning `&Embedded` fixed it.
- `iter().zip(0_u32..).skip(n)` walks n items in a debug build: a test went from 0.5 to 45 seconds. Use `enumerate().skip(n)`.
- A rare path inside a hot function (`Nesting::push` past 32 items, the id texts in `Ids`) cost every caller instructions until it moved to a function marked `#[inline(never)]`.
- The breaks showed the first method set table (depths per id) was more than needed: one state per id decides at the first depth.
- Ids of a method set table count the fields too: a boundary test for 32 ids needs 30 methods beside 2 fields.
- `/tmp/breaks/run.py` also mutates the `mod tests` inside a `lib.rs` (its `#[cfg(test)]` check comes after it skips `#[` lines): ignore survivors past that line.

Next slices, in order: generics (substitution that makes types, instances, unification, core types, then `implements`), then the checker. `Walk::enter` compares defined types by number, which instances must change to Go's `Identical`. Instances need the hashing mode of the type writer.
