---
name: gocheck slice 11b-2, bodies of straight-line statements
description: Read before slice 11b-3 (func literals, local types) or 12 (control flow); Go facts on statements
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 124 (`feat(gocheck): check bodies of straight-line statements as go/types does`). `crates/gocheck/src/CLAUDE.md` ("Statements") and the crate `CLAUDE.md` (results, breaks "Bodies of statements", `check/bodies`) hold the design. gocheck-calls.md has 11b-1.

Scope: body checked when every stmt is `built::Straight` but `Other` (decl const/var, expr, send, incdec, assign/:=/op=, go, defer, return, block, empty/bad). Local `type` and all control flow declined. Next: 11b-3 = function literals + local types; 12 = control flow.

Code: `stmt.rs` (func_body, usage, stmt, expr_stmt, suspended_call, inc_dec, assign_stmt, return_stmt, is_terminating), `assignments.rs` (init_vars, assign_var, assign_vars, short_var_decl, lhs_var), `local.rs` (decl_stmt via resolve::walk_specs). `expr::ExprKind` returned by raw_expr/expr_internal/call_expr; `binary::{Operation, operate}`; `delayed::process_delayed(check, top)`; `ident::use_expr(check, e, lhs)`; `Checker::used` and `Checker::panics: HashSet<(file, ExprId), BuildMix>`; `Env::results`.

Go facts / traps:
- ExprId is per file: key anything checker-wide by (file, ExprId). A Vec of panics in Env cost +2% (Env clones); a Checker set with SipHash cost 9% of a body check: use `gotypes::BuildMix`.
- Go's indexExpr value case calls `x.typ().Underlying()` before isComplete: Go 1.27 panics there on a type without an underlying yet (`type T struct{ x [[0]B{}[0][0]]int }; type B T`). Fixed with `resolve_under` in index_expr.
- `x++` evaluates x twice (binary re-evaluates s.X) and assignVar a third time: an index error is reported 3 times. Overflow of `c--` on a constant is reported with no position.
- Errors with `invalid operand` are dropped only after a first error: an invalid call with no earlier error still reports "is not used" unless the kind is statement.
- shortVarDecl/declStmt run processDelayed before declaring: delayed errors come before `redeclared`/`no new variables`.
- Go reports no error for `func (w *1.5) m()`.
- Breaks judged harmless must be run against 300k records (big13.py): 4 of 37 were caught there.

Proof: 1,310,290 records seeds 1-5 agree; breaks 370 -> 33 pass, all explained; check/bodies 4.6 ms vs 43.5 ms; old cases +0.3 to 1.9% instructions.
Scratch (lost with container): /tmp/brk/gen13.py, big13.py, /tmp/s14/count.py (answered with a body), /tmp/cg/delta.py (per-function callgrind diff), /tmp/gp (go/types one-file runner, keep no .go besides main.go there).
