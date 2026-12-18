---
name: gocheck slice 4, struct and function types
description: Read before the next checker slice (interface types, selectors, literals) or a break round
---

Thread "Build Go constants and checker types", 2026-12-09. PR 96 (`feat(gocheck): check struct and function types as go/types does`, merged 2026-12-09, main 0ce8d63; the lead thread was told). `crates/gocheck/CLAUDE.md` (numbers, benchmark, break tally and traps) and `crates/gocheck/src/CLAUDE.md` ("Struct and function types", "Left out until something can reach it") hold the design. Only what they do not say is here. gocheck.md and gocheck-types.md have slices 1 to 3.

API changes other crates meet:
- gocheck: `FileInfo::implicit(Id<Field>)`, `FileInfo::func_scope(Id<FuncType>)`, `Unchecked::FuncCall`. Still `Unchecked` for interface types, selectors, composite literals, type parameters, built-in calls, calls of function values, functions, imports, and a struct tag that is no UTF-8.
- gotypes: `Types::struct_of(fields, tags)` (no duplicate check), `incomparable_field`, exports `Ids` and `deref`.

State that must go on:
- Gate files: `src/tests/recorded.tsv` by hand (`-gate hand`, 384,579 bytes) and `src/tests/random.tsv` (`-gate random`, 611,271 bytes). Each must stay under 1,000,000 bytes: random packages of the next slice need a third file or fewer than 1,200 records.
- Recorder answer has six parts. `built.go`: `plain` (syntax), `built` (what go/types reached), `mayDecline` (two answers when Go panics). All three and `src/built.rs` change together.
- `checker.rs` is at 471 lines, `render.rs` (tests) at 398.

Lessons not in the repo notes:
- Break verdicts are wrong on a busy machine: the deep-nesting tests fail by themselves when a release build or callgrind runs beside the four workers, so every break counts as caught. Run rounds idle. `/tmp/brk/run.py` now stores the failing tests with each verdict (lost with the container: write that in again).
- Running `run.py run <ids>` overwrites `results.json`: copy it first.
- `RECORDED_SHORTEST` takes a path. `RECORDED_SHORTEST=1` writes a file named `1` into the crate.
- A renderer bug can look like a checker difference: sorting `name@pos` texts put `s2@` before `s@`. Sort by the name, then write.
- What reading Go's source got wrong and Go's answer fixed: `errpos` moves every part of an error, not only the first; go/parser never sets `TypeParams` on a function type that is an expression; `x, y ...int` becomes two fields, `x` with a bad expression.
- Breaks found what 1.3 million random records did not: Go's shared `seen` in `comparableType` (a struct that holds itself, compared before `validType` runs), the `dynamic` flag for interfaces in a compared struct, a defined or struct-typed field before the field that closes a cycle, and that scope positions were not recorded at all (now `name@pos` in the scopes part).
- Speed: `valid_type` through `nested` for every defined type cost 1.6% on the types case; a defined type whose right-hand side holds no values now ends at once. Sharing `declare` with parameters costs package objects 20 instructions each, accepted.

Next slices, in Go's order: interface types (methods, embedded interfaces, type sets are in gotypes already), selectors and composite literals, built-in calls, functions and statements (function calls, `Signature.scope` is kept for bodies), imports, type parameters.
