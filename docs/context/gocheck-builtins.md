---
name: gocheck slice 10, built-in calls
description: Read before the next checker slice (functions and statements, imports) or a recording
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 119 (`feat(gocheck): check calls of built-in functions as go/types does`, merged 2026-12-11, main 48fd1c9). `crates/gocheck/src/CLAUDE.md` ("Built-in calls") and the crate `CLAUDE.md` (results, break tally, `check/builtins`) hold the design. gocheck-asserts.md has slice 9.

API changes other crates meet:
- gocheck checks calls of every universe built-in but `append` (still `Unchecked::BuiltinCall`; needs Go's `arguments` from the functions slice). Files: `builtins.rs`, `makes.rs` (make/new/copy), `numbers.rs` (complex/real/imag/min/max), `declinfo.rs` (Decl/Declares/Group moved out of checker.rs).
- `Env::call_or_recv` = Go's hasCallOrRecv, per declaration (Go's `environment`); the first large file caught it as a Checker field.
- `assignment(check, x, Option<TypeId>, ctx)`: None = Go's nil target. `expr::{Wanted, exclude}` = Go's exclude. `Index` carries the type (`Index::typ`). `Since::{Go1_21, Go1_26}`, `Lang(u16)`. `gotypes::Builtin::arity`.
- Recorder: `called.go` (hand), `calling.go` (random, `g.calls` = 2 of 3 packages of any kind). `mayDecline`/`built` only count `append` now.

State that must go on:
- Gate files: `recorded.tsv` about 773,000 bytes (946 packages by hand at two versions), `random.tsv` about 737,000. Limit 1,000,000 each.
- 1,309,420 records (seeds 1 to 5) agree; 399,430 answered ones call a built-in.

Go facts found:
- `length and capacity swapped` stands at the length (argList[1] counts the type).
- Go 1.27 panics on `type U [len(new(U))]int` and `type U [len(make(U, 1))]int`; the checker says stuck. Answered: `type V [cap(*new(V))]int` (cycle).
- A builtin `return false` where x is already invalid is the same as true: call_expr invalidates. `raw_expr` sets x.expr for every expression, so Go's `x.expr = call` is not written.

Lessons:
- `serve::tests::seeds::the_seeds_with_selection_ranges_get_the_answers_of_gopls` (rgopls) failed once in the pre-push gate on an unrelated change and passed 3 times after: flaky, like `stale`.
- Build the recorder to another path while a recording runs (`survive.go` re-executes its own binary).
- Scratch (lost with the container): `/tmp/s10/one.sh` (Go vs Rust full answer), `/tmp/s10/stat` (answered records calling a built-in), `/tmp/brk/gen10.py`, `/tmp/cg/mk.py` (makes the callgrind crate's main.rs from a bench file).

Next slices: function declarations, bodies and statements (with append and calls of functions), imports (Importer API agreed with the server thread: `trait Importer { fn import(&mut self, store, path, dir) -> Result<PkgId, String> }` in `Config::importer`, err = "could not import P (msg)", `Unchecked::Import` until then), type parameters.
