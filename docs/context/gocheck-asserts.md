---
name: gocheck slice 9, type assertions
description: Read before the next checker slice (built-in calls, functions) or a recording
---

Thread "Build the Go type checker", 2026-12-10, Opus 5.5 medium. PR 111 (`feat(gocheck): check type assertions as go/types does`). `crates/gocheck/src/CLAUDE.md` ("Type assertions", "Left out") and the crate `CLAUDE.md` (results, break tally "Type assertions", benchmark `check/asserts`) hold the design. gocheck-indexes.md has slice 8.

API changes other crates meet:
- gocheck: type assertions are checked (`src/assert.rs`, `Built::TypeAssert`). `Built::Other` is now only function literals. Still `Unchecked` for function literals, type parameters, built-in calls, calls of function values, functions, imports.

State that must go on:
- Gate files: `recorded.tsv` about 738,000 bytes (915 packages by hand at two versions), `random.tsv` about 718,000. Limit 1,000,000 each.
- Recorder: `asserted.go` (hand), `asserting.go` (random; `g.asserts` = three of four selecting packages; about 5% of answered random packages assert).
- 1,309,150 records (seeds 1 to 5) agree; the slice agreed on the first run, no fix needed.

Go facts found:
- The parser never puts an assertion where a type is read (`var b x.(int)` is a syntax error), so that arm of `typ_internal` is unreachable.
- `missingMethod` reports a name found in other letters only when it is a method: `struct{ M func() }` against `m()` is plain `missing method m`.
- `missing_cause` returns None (Go panics) only for instances or type parameters.

Lessons:
- `serve::tests::stale::packages_that_a_change_makes_stale_are_asked_for_again` of rgopls failed once in `cargo xtask check` on an unrelated change and passed 3 times after: a flaky timing test of the server thread.
- `/tmp/cg/main` builds from a worktree at `/tmp/s8/main`: recreate it at origin/main (`git worktree add --detach`) before counting, and remove it before committing.
- Scratch: `/tmp/s9/stat` counts answered records with assertions; `/tmp/brk/gen9.py` makes the breaks.

Next slices: built-in calls, functions and statements (brings type switches and methods with receivers), imports, type parameters.
