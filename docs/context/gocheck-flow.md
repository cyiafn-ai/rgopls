---
name: gocheck slice 12a, control flow without labels
description: Read before slice 12b (labels, goto, range, type switch, select); Ctxt design, Go facts, proof
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 127 (`feat(gocheck): check if, switch and for without labels as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Control flow"); results, bench, breaks: crate `CLAUDE.md` ("Control flow").

Code: `flow.rs` (condition, if_stmt, for_stmt, switch_stmt, switch_tag, multiple_defaults, case_values, go_val -> `Seen`), `terminating.rs` (is_terminating, is_terminating_switch, has_break; labels not yet), `stmt.rs` `Ctxt(u8)` bits BREAK_OK, CONTINUE_OK, FALLTHROUGH_OK, FINAL_SWITCH_CASE, IN_TYPE_SWITCH (type-switch bit not set by anything yet), `open_scope`, `stmt_list` (trims trailing empty stmts). `comparison::case_comparison`. `FileInfo::stmt_scope` (map by StmtId) replaced block_scopes. `built.rs` Straight gains If/Switch/For/Branch; Branch built only without label and not goto. Recorder rule in built.go matches.

12b must: allow LabeledStmt, goto, labelled branch (labels.go), RangeStmt (go1.22 per-iteration vars), TypeSwitchStmt (set IN_TYPE_SWITCH, caseTypes), SelectStmt/CommClause; extend has_break with labels and Labeled/Case/Comm arms of is_terminating.

Go facts: `multiple defaults (first at file:line:col)`; duplicate key = Int64Val, else Uint64Val, else exact Float64Val, else string; comparison errors in a switch read `invalid case v in switch on t (cause)` at the case value; missing tag = constant true, text "true"; post stmt `:=` is `cannot declare in post statement` and its lhs still used; case value converted to tag type first, so `case "a"` on int fails before compare.

Proof: all 1,310,670 records seeds 1-5 agree (~417k with flow); breaks 220 -> 13 harmless; check/flow 4.4 ms vs 43.7; old cases -0.22..+0.36% instructions. Recorder /tmp/gocheck-rec20, records /tmp/s18, breaks /tmp/brk/gen17.py, run17.py, big17.py (lost with container).
