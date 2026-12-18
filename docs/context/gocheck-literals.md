---
name: gocheck slice 7, composite literals
description: Read before the next checker slice (index and slice expressions, built-in calls) or a recording
---

Thread "Build Go constants and checker types", 2026-12-10. PR 105 (`feat(gocheck): check composite literals as go/types does`, merged 2026-12-10, main 75def1c; the lead thread was told). `crates/gocheck/CLAUDE.md` (numbers, benchmark, break tally "Composite literals") and `crates/gocheck/src/CLAUDE.md` ("Composite literals", "Where Go does not come back", "Left out") hold the design. Only what they do not say is here. gocheck.md, gocheck-types.md, gocheck-shapes.md, gocheck-faces.md and gocheck-selectors.md have slices 1 to 6.

API changes other crates meet:
- gocheck: composite literals are checked. Still `Unchecked` for index and slice expressions, function literals, type parameters, built-in calls, calls of function values, functions, imports. `Checked::stuck` is now also true where Go never ends on a lookup.
- gotypes: `Walk::descend(store)` ends a walk twice as deep as the store has types and sticks the types. A lookup or method set in two unnamed structs that embed each other (`type T struct{ y U }; type A struct{ B }; type U = struct{ A; *B }; type B = struct{ U }`, name not found) never ended before, on main since selectors.

State that must go on:
- Gate files: `recorded.tsv` 683,936 bytes (846 packages by hand at two versions), `random.tsv` about 703,000 bytes. Limit 1,000,000 each.
- `checker.rs` is at 497 of 500 lines (`Checker::hint` was the last field that fits).
- The recorder's children write an empty line when they reach their first package. The parent kills a child that is silent for 5 s after that (60 s before) and writes `silent\nor\npanic`. Six packages by hand are silent, so every recording costs 30 s more. `-show N` prints package N without asking Go.

Lessons:
- The gate denies `#[inline(always)]` (clippy `inline_always`). When a helper gets a second caller and stops being inlined (0.4% here), remove the second caller instead: the hint for a literal waits in `Checker::hint` and `element` goes through `expr`.
- `cargo clippy -p gocheck` without `--all-features --locked -- -D warnings` as the gate runs it printed nothing for lints that the gate refuses. Run `cargo xtask check` early.
- Callgrind by source line (`/tmp/cgs3/byfile.py`, lost) found the lost inlining at once: the `fn` line and the `}` of the function had the new counts.
- The cloud machine restarted twice in this slice. /tmp survived, running background jobs did not, and a break worker can be left broken: copy `crates/` into the workers again before the next round. After the restart timings were noisy (medians up to three times the lowest).
- Breaks by hand that drop a statement often do not compile for an unused import. Use an always-false test (`check.files.get(usize::MAX).is_some()`) to switch a line off.
- Random packages caught two breaks that 67 packages by hand missed (a bad expression as an element, an index past the end met twice). Run survivors against 300,000 records before explaining them.
- Scratch tools in /tmp (lost with the container): `one.sh`, `rec.sh`, `big5.sh`, `recall.sh`, `/tmp/brk/{run.py,big.py,manual7.py}`, `/tmp/cgs3/run.sh`, `/tmp/s7/{stats.py,tally.py}`.

Next slices, in Go's order: index and slice expressions (`index.rs` has the start), built-in calls, functions and statements (brings methods with receivers and function literals), imports, type parameters.
