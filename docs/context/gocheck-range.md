---
name: gocheck slice 12b-3, range statements
description: Read before slice 13 (imports) or 14 (type parameters); what landed, Go facts, gate split, scratch tools
---

Thread "Build the Go type checker", 2026-12-12, Fable 5.2 high. PR 130 (`feat(gocheck): check range statements as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Range"); results, bench, breaks: crate `CLAUDE.md`. With it every statement is checked; `built.rs` has no `stmt_built` any more, only imports, type parameters, generic receivers and unsortable interfaces decline.

Code: `range.rs` (range_stmt, key_val_of, declared, iterated, init, assign, range_key_val, yielded), `Since::Go1_22`/`Go1_23` (bits 512, 1024), `builtins::under_of` is pub (Go's arrayPtrDeref of the type under). Slice 14 must change `range_key_val` to Go's `commonUnder` with the send-only condition per term and add the cause `in yield type, ...`.

Go facts: the range value is checked before the statement's scope opens; variables of `:=` are declared after both are made, scope from the body's `{`; a variable whose type is nil or exactly `Typ[Invalid]` (pointer compare, an alias of invalid is not) gets the invalid type and counts as used, and with `=` its lhs is not read at all; so `type A = undefined; for _, v := range []A{}` reports v unused. Over an integer x itself is assigned (`range clause` context, overflow of `1 << 100` reported there), and without variables `assignment(x, nil)`; that still runs in a file older than go1.22. `for s[0] := range` is `invalid syntax tree: cannot declare s[0]` (hard) then `no new variables` (hard). `hasCallOrRecv = false` in rangeStmt is unobservable in go/types (left out). `ctxt` vs `inner` handed to rangeStmt is the same: the body block strips the bits.

Gate: hand gate is two files now, `recorded.tsv` (first 1,200 lines) and `recorded2.tsv`; hand packages are recorded at "" and go1.12, so version tests use `//go:build` lines in multi-file packages (`rangedPackages`). Recorder fix: `survive.go` adds `\nor\nunbuilt` to `overflow`/`silent` when `mayDecline` (non-UTF-8 struct tag).

Proof: all 1,311,440 records seeds 1-5 agree from the first run (261,194 with range); breaks 152 one-line + 44 by hand, 8 harmless; check/ranges 9.3 ms vs 83.9; old cases -0.01..+0.15% instructions.

Scratch (lost with container): recorder /tmp/gocheck-rec23, records /tmp/s23 (rec.sh, count.py counts range), /tmp/s11/q.sh, /tmp/s13/cmp.sh, breaks /tmp/brk/gen20.py, run20.py, hand20.py (by-hand; an unused import makes a break not compile, write `let _ = name;`), bigall20.py (survivors on r4), callgrind /tmp/cg.
