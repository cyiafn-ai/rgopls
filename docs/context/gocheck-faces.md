---
name: gocheck slice 5, interface types
description: Read before the next checker slice (selectors, literals, calls) or before touching type sets
---

Thread "Build Go constants and checker types", 2026-12-09. PR 99 (`feat(gocheck): check interface types as go/types does`, merged 2026-12-09, main 9a5b157; the lead thread was told). `crates/gocheck/CLAUDE.md` (numbers, benchmark, break tally) and `crates/gocheck/src/CLAUDE.md` ("Interface types") and `crates/gotypes/src/CLAUDE.md` ("Type sets") hold the design. Only what they do not say is here. gocheck.md, gocheck-types.md and gocheck-shapes.md have slices 1 to 4.

API changes other crates meet:
- gotypes: `fill_interface` (complete an interface made before its elements were read), `Types::watch()` -> `Watch` with `Found::{Twice, Early, Long}`, `settle_type_set`, `overlapping_term`; `distinct` is gone; `identical` of two aliases not read to their ends is true.
- gocheck: interface types are checked. Still `Unchecked` for selectors, composite literals, type parameters, built-in calls, calls of function values, functions, imports, and an interface type with more than 12 method names of which two are equal (Go's sort is stable only up to 12; a port of pdqsort would lift it).

State that must go on:
- Gate files: `recorded.tsv` 518,127 bytes (662 packages by hand at two versions), `random.tsv` 652,795 bytes (1,200 records). Limit 1,000,000 each.
- Recorder answer has seven parts (the type sets are the seventh). `built.go` and `src/built.rs` change together, also `sortable`.
- `checker.rs` is at 494 of 500 lines: split it before adding to it.
- A path with `..` in a `CLAUDE.md` in backticks that ends in `.rs` is refused by the context check: name the test module in words.

Go facts that reading the source did not give:
- A type set is computed at first ask, also inside `Identical` in the middle of a declaration, and its errors are reported right then. Hence `settle` before every observable event. A break of one `settle` place needs a hand package with two delayed things in a known order; an explicit duplicate in an interface literal is reported at once when a conversion computes the set, so use another delayed error after it (`map[[]int]int(nil)`).
- The Go version that decides is the one of the file where the set is first asked. A `//go:build` line cannot give a file a version below go1.21, so only the package version makes a file early: two-file packages at go1.12 with one tagged file test this.
- The receiver of a method is read from the name of the declaration after that method's signature is checked: a cycle found meanwhile makes it the interface from then on (`func (interface).m`).
- `assignableTo` asks `Identical` before the name test, and that computes both sets.

Lessons:
- Speed: a helper called before every error and declaration must be a flag read in the caller (`#[inline]` fast path, the work in a second function): 115 instructions a line otherwise. An extra argument through `type_expr` for the one caller that names a declaration cost 1%: a second entry (`defined_type`) took it out. First count +4.6%, final +0.4 to +1.4%.
- `getenv` in a scratch program distorts the small case.
- `big.py` (survivors against 300,000 records) needs `CHANGED=1` like the run, or it tests other breaks.
- One of 1.3 million random records found a fault that was on main (unread aliases compared). Check a difference against a worktree of main before looking for it in the slice.
- Scratch tools were in /tmp and are lost: `rec.sh`, `short.sh` (REL=1), `shrink.py`, `one.sh`, `big5.sh`, `/tmp/brk/{run,manual5,big}.py`, `/tmp/cgs3/run.sh`.

Next slices, in Go's order: selectors and composite literals, built-in calls, functions and statements, imports, type parameters.
