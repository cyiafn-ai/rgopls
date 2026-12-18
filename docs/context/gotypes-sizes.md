---
name: gotypes sizes and alignments
description: Read before using Sizes of gotypes (Sizeof, Alignof, Offsetsof) or building the next gotypes slice
---

Thread "Build Go constants and checker types", 2026-12-08. PR 63 on `crates/gotypes` (merged, main b1239d5; the lead thread was told). The crate's `CLAUDE.md` and `src/CLAUDE.md` hold the design, benchmark rows and break tally. Only what they do not say is here.

Use:
- `Sizes::of(compiler, arch) -> Option<Sizes>` is Go's `SizesFor` ("gc" or "gccgo"), `Sizes::DEFAULT` is gc/amd64. `sizes.alignof(store, typ)`, `sizes.sizeof(store, typ)`, `sizes.offsetsof(store, &[ObjId])`, each `Option`, `None` where Go panics. `Sizes` is `Copy`, 24 bytes.
- Not there: the checker's `offsetof` through a path of fields, and Go's `sizes_test.go` (needs the checker).

Go facts found (each has records):
- An untyped string type is aligned to a word, also where the largest alignment is 2 (gccgo/m68k), and has no size. `[0]P` of a type parameter has size 0 and no alignment.
- `isTyped` looks at the type itself: a defined type or alias over an untyped basic type is a word.
- The gc `Sizeof` of a struct panics when offset plus size of the last field overflows (its `align` asserts), where the standard sizes return the wrapped negative number. `Offsetsof` returns the wrapped negative offset once, then -1.
- The empty struct `align64` of `sync/atomic` or `internal/runtime/atomic` is aligned to 8 even on 386.
- Go measures the last field of a struct twice, so nested structs double per level.

Recorder: records `size <program>` and `sizesfor <compiler> <arch>`; packages 4 and 5 of a program are the two atomic packages; programs of sizes use their own random stream (`r.sizes`) so the other programs of a seed stay the same. The gate file has 6,307 records.

Lessons:
- All 715,900 answers agreed at the first comparison, and the break run still found dead code: a guard for sizes below 1 that no caller could reach, and a special case for the empty struct that the general walk already answered. Removing the special case made the initial values of the walk observable.
- Reading the 16 bytes of a type before asking `under` and `is_type_param` halved every size case. Only defined types and aliases need them.
- `bench.rs` is at 476 of 500 lines: the next benchmark cases need a second example file or a split.
- Break tool: `/tmp/breaks/run.py gotypes 4 sizes.rs` (lost with the container).

Next slices, in order: method sets and lookup of fields and methods (Go's lookup.go, methodset.go, selection.go: `LookupFieldOrMethod`, `MissingMethod`, `NewMethodSet`, `Selection`), then generics.
