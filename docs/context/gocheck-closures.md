---
name: gocheck slice 11b-3, function literals
description: Read before slice 11b-4 (local types) or 12 (control flow); Go facts on funcLit, isComplete rings
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 125 (`feat(gocheck): check function literals as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Function literals"); results, bench, breaks: crate `CLAUDE.md`. gocheck-bodies.md has 11b-2.

Code: `literals.rs::func_lit`; `Delayed::FuncBody { file, body, sig, decl, iota }`; `delayed.rs::run` (the match); `stmt::func_body(check, body, sig, (decl, iota))`; `Built::FuncLit` replaced `Built::Other`; `funcs.rs::wanted_methods` split from `declare_wanted`.

Go facts:
- A func lit body keeps the decl and iota of where it is written (Go's closure keeps check.environment).
- `x <<= y` constant overflow: Go's opPos of an operand with no expr gives no position.
- missingMethod declares a wrong-signature method again for the cause: a cycle through it is reported twice.
- isComplete walks a ring of names that a broken file leaves (none on objPath) until Go's stack overflows: `is_declared` declines Deep after decls.len()+1 steps.
- Delayed checks run with env of file 0 at package level (obj_decl restores env); `enter(file)` of MapKey/Embedded/ValidRecv survive breaks because a check before in the same decl enters the file already.

Proof: 1,310,388 of 1,310,390 (2 known silent/overflow); breaks 39 -> 4 pass; check/closures 2.69 ms vs Go 16.7; old cases -0.3 to +0.8% instructions (3 rounds).
Tools (lost with container): `/tmp/s16/dd2.py` ddmin over a multi-file record (files joined by \x01, predicate on Go stderr), `/tmp/s16/try.py 'f1|f2'`, `/tmp/brk/gen15.py`, `/tmp/gocheck-rec18`. A record key's files are space-separated url-encoded words: never quote them as one text.
