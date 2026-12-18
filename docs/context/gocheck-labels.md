---
name: gocheck slice 12b-1, labels and goto
description: Read before slice 12b-2 (type switches, select) or 12b-3 (range); label pass design, recorder order rule
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 128 (`feat(gocheck): check labels and goto as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Labels"); results, bench, breaks: crate `CLAUDE.md` ("Labels").

Code: `labels.rs` (labels, block_branches, stmt_branches, labeled, branch; `Block` with parent ref, `Walk` state); `terminating.rs` takes `Label = Option<&str>`; `Env::has_label`, per body as Go's `environment.hasLabel` (it was a sticky `Checker::has_label` until PR 129 fixed it, see gocheck-typeswitch.md); `Files::line`. `Straight` enum removed: stmt/terminating/has_break match `Stmt`; `stmt_built` = not TypeSwitch/Comm/Select/Range. 12b-2/3 must remove those from `stmt_built` and fill the arms in `stmt` (they decline now); labels.rs and terminating.rs already handle them.

Go facts: unused labels come from a map (random order). Recorder (`check.go errors()`) sorts each run of code 122 errors within one function body (innermost FuncDecl/FuncLit) by position; a run can span two bodies because a func lit body is checked before the outer labels pass. Label scope has no parent, not in Info.Scopes. Duplicate label: soft, `label L already declared` + `other declaration of L`, no Def recorded, but forward gotos still resolve to the new object. Jump-over-decl line uses //line-adjusted line. `goto` left over: `jumps into block` if label in scope else `label L not declared` (hard errors).

Proof: all 1,310,850 records seeds 1-5 agree (~1/5 with labels); breaks 177 -> 13 harmless; check/labels 5.3 ms vs 55.1; old cases within 0.12% instructions. Recorder /tmp/gocheck-rec21, records /tmp/s19, breaks gen18/run18/big18 (lost with container).
