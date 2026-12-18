---
name: gotypes methods of instances
description: Read before using methods of instances in gotypes, counting instructions, or building implements
---

Thread "Build Go constants and checker types", 2026-12-09. PR 71 on `crates/gotypes` (generics part 2, merged, main e1aac30; the lead thread was told). The crate's `CLAUDE.md` (numbers, break tally, the speed story) and `src/CLAUDE.md` ("Methods of instances", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `num_methods(store, typ)`, `expand_method(&mut store, typ, index) -> Option<ObjId>` (Go's `Named.Method`), `fulfil(&mut store) -> bool` (makes what the last question needed; `settled` loops on it), `Need::{Under, Method, Methods}` from `store.instances.pending()`.
- `lookup_field_or_method`, `method_set`, `missing_method` go through instances when asked through `settled`. A lookup makes one method, a method set all methods of an instance.
- `selection_string` returns `Option<String>` (None for a method without a receiver or function type). `add_method` refuses an instance.
- Inside the crate: `methods::listed(cx, (typ, &named)) -> Cow<[ObjId]>`, `methods::search`, `under::as_defined(store, typ) -> Option<(TypeId, &Named)>`, `Types::named_at`.

Recorder:
- Record `meth`, words `method:I` (makes method I of the type on top, leaves it) and `roll:N`, in `tools/gofixtures/methods.go` with random stream 31. `-gate methods > src/tests/methods.tsv` is the fourth gate file (947,329 bytes, limit 1,000,000; 720 rounds).
- `look`, `mset` and `missing` ask through `fresh.ask`, which runs the program again after a Go panic: Go leaves an interface with the set of every type after a panic for its type set, so a second question on the same types answers differently. Rust keeps what failed as failed.
- `GOFIXTURES_WHY=1` now also explains panics inside `look`, `mset`, `missing`.
- `/tmp/ask.sh` (records on stdin, Go's answer and the Rust comparison) is lost with the container: it must hash answers over 64 bytes as `recorded::shorten` does.

Lessons:
- Count instructions in a scratch crate that copies the workspace's `[profile.release]` (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, plus `debug = 1`). Without it the counts said 0 to 3 in 100 fewer while the real build ran up to 21 in 100 more, and the benchmark's clock was right.
- What the LTO build lost: a small predicate (`Wanted::is`) stopped being inlined into a loop when the function around it grew (fix: two comparisons inline, the rest in `#[inline(never)]` functions); a big function (`Table::add`) with a second call site was no longer inlined (fix: one loop over one list, `Cow` for the rare case); a 28-byte struct copied out of an arena (fix: hand out `&Named`).
- An exhaustive list of `Type` variants in a second file trips the duplicate check: use `if let` and `matches!`.
- A break that survived (`&&` for `||` in the walk's identity test) can be equivalent: reason it through before adding a test.

Next: `implements`/`Satisfies`/`AssertableTo`/core types and validation in `instantiate`, then unification and inference, then the checker.
