---
name: gocheck slice 12b-2, type switches and select
description: Read before slice 12b-3 (range); what landed, Go facts, the hasLabel fix, scratch tools
---

Thread "Build the Go type checker", 2026-12-12, Fable 5.2 high. PR 129 (`feat(gocheck): check type switches and select as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Type switches and select"); results, bench, breaks: crate `CLAUDE.md`.

Code: `typeswitch.rs` (type_switch, guard, clauses, clause_var, is_nil, case_types), `flow.rs` `select_stmt` + `communicates`, `multiple_defaults` now pub and for both clause kinds, `assert.rs` `Assertion::{Expr, Case}` + `type_assertion`, `terminating.rs` TypeSwitch and `is_terminating_select`, `FileInfo::clause_var` (Go's Implicits for a clause; render writes it before the clause's scope line), `tests/switches.rs` + `deep::checked_tree` (reader gets the tree). `stmt_built` declines only Range now. Long exhaustive `Stmt` matches were replaced with `if let ... else if let` chains (wildcards are denied, chains are not).

Fault found on main (from PR 128): Go's `hasLabel` is a field of `environment`, so each funcBody starts without it. It is `Env::has_label` now (`enter` resets it). Only a statement Go does not check shows it: a label in a `select` clause that neither sends nor receives. gocheck-labels.md said "sticky like Go": wrong.

Go facts: clause var declared at lhs pos, scope from the clause's colon, pkg = the package; lhs recorded as def of nothing; type = the one case type (also when invalid or a duplicate), else x's type, invalid type if x is no interface; `_ := x.(type)` is soft NoNewVar; "previous case" spans the whole earlier expr (expression switch: its start only); a case of an invalid type (also alias of one) is skipped before the duplicate test; select clause invalid = whole clause unchecked, no scope; parser makes only one rhs and only Send/Assign/Expr in a comm clause; type switch or select inside a switch clause clears fallthrough bits (`inner`).

12b-3 must: remove Range from `stmt_built`, fill `Stmt::Range` in `stmt` (Go's range.go, 287 lines: go1.22 per-iteration vars, range over int, func iterators, strings, channels, maps), allow RangeStmt in `built.go`. labels.rs and terminating.rs already handle Range.

Proof: all 1,311,120 records seeds 1-5 agree (~296k with either); breaks 133 one-line + 42 by hand, 11 harmless; check/switches 8.4 ms vs 59.9; old cases -0.50..+0.22% instructions. `recorded.tsv` is 971 kB of the 1 MB limit: the next hand packages need a second file (split like random.tsv/random2.tsv, see `tests/recorded.rs`).

Scratch (lost with container): recorder /tmp/gocheck-rec22, records /tmp/s22 (rec.sh, count.py), /tmp/s11/q.sh file.go (full diff), /tmp/s13/cmp.sh file.tsv, breaks /tmp/brk/gen19.py, run19.py, hand19.py (by-hand substring breaks, use when many one-line breaks do not compile), bigall19.py (survivors on 300k), callgrind /tmp/cg (mk.py, run.sh; refresh /tmp/s8/main with git archive).
