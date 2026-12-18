---
name: gocheck IgnoreFuncBodies
description: Read before wiring gocheck's ignore_func_bodies into the server or recording without bodies
---

Thread "Build the Go type checker", 2026-12-13. PR 160, main 0bb0d02. `Config::ignore_func_bodies` = Go's `IgnoreFuncBodies`: Go reads it in three places only (decl.go funcDecl body, literals.go funcLit body, resolver.go unusedImports). The server (`rgopls/src/typecheck/mod.rs`) passes `false`; using it for dependencies is the server thread's decision (gopls's choice must be checked first).

Recorder: `-nobodies` (word `nobodies` after `v=VER` in each record key), `-gate bodiless` = hand packages at the newest version + 400 random, split in thirds into `src/tests/bodiless{,2,3}.tsv` (`split -n l/3`). Proof: 2,038 gate records, 403,287 large records (seeds 1 and 2 with -nobodies) agree first run; forcing the option off makes 159 of 1,125 differ. Breaks 11: 10 caught, 1 no compile.

With slice 14 done (PR 158) and this, the plan in gocheck-plan.md is finished; only cgo is left, when a marker test needs it.
