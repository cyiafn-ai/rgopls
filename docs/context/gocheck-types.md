---
name: gocheck slice 3, type declarations
description: Read before the next checker slice (struct, func, interface types) or before touching late types in gotypes
---

Thread "Build Go constants and checker types", 2026-12-09. PR 92 (`feat(gocheck): check type declarations as go/types does`, merged 2026-12-09, main 6d874e9; the lead thread was told). `crates/gocheck/CLAUDE.md` (numbers, benchmark, the 69 breaks that pass, three break-run traps) and `crates/gocheck/src/CLAUDE.md` ("Types", "Where Go asks", "Where Go does not come back") and `crates/gotypes/src/CLAUDE.md` ("Types that are declared late") hold the design. Only what they do not say is here. gocheck.md has slices 1 and 2 and the tools.

API changes other crates meet:
- gotypes: `Alias.rhs` and `Alias.actual` are `Option<TypeId>`, `Named` has `rhs: Option<TypeId>`; new `declare_named`, `declare_alias`, `set_rhs`, `settle_declared`, `resolve_under`, `resolve_alias` (`late.rs`), `declare` is public, `Types::stuck()`/`stick()`.
- gocheck: `Checked::stuck` (Go 1.27 would not have answered: endless or panic). Still `Unchecked` for struct, func, interface types, type parameters, built-in calls, functions, imports.

State that must go on:
- The gate file `crates/gocheck/src/tests/recorded.tsv` is 883,867 bytes of the 1,000,000 limit for `include_bytes!`: the next slice needs a second gate file (as gotypes has eight).
- `crates/gocheck/src/checker.rs` is at 498 of 500 lines: split it before adding to it.
- Recorder words: `unbuilt`, `endless` (rule `namesRing` in `built.go`, `names_ring` in `src/tests/ring.rs`), `panic`, and `panic\nor\nunbuilt`.

Lessons not in the repo notes:
- Go memoizes `under` and `unalias` at first asking, and that is observable: whether a type inside itself ends up invalid depends on who asked before the cycle was found. Reading Go's source did not find the asking places; a Go built with a print in `resolveUnderlying` and `unalias` did (recipe in the crate CLAUDE.md; an overlay is refused for a toolchain in the module cache).
- A variable whose type is an alias of the invalid type is an invalid operand in Go (`ident` tests `isValid`); only a conversion `A(1)` gives an operand of such a type. Packages by hand that want that operand must convert.
- Speed: every public gotypes question that made a `Compare` for a type that needs none cost the old cases (unalias for non-aliases, identical for equal ids or two basics, comparable for basics). `Option<Pos>` in `Operand` cost 8 bytes per operand; `Pos::NONE` instead. Late cells allocated for every store cost 4 allocations per small check; they now exist only once a checker declares a type.
- Scratch tools were in /tmp and are lost with the container: `/tmp/big5.sh` (five large comparisons), `/tmp/cgs3/run.sh` (callgrind, scratch crate per side against a worktree of main), `/tmp/brk/run.py` with `LIMIT` and `RESUME`, `manual.py` (breaks by hand), `big.py` (survivors against a large file).

Next slices, in Go's order: struct, func and interface types (methods, embedded fields, `validType` through structs, composite literals), built-in calls, functions and statements, imports, type parameters. Go's `internal/types/testdata` becomes a corpus once functions exist.
