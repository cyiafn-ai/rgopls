---
name: rgopls implementations
description: Read before touching golang/implementation, method references, or the next request slice
---

Lead thread, 2026-12-15. PR 165 merged (main ae0eebc; plan doc rev 373). Marker 83 (13 implementation tests). Rules: `golang/implementation/CLAUDE.md`, proof in `golang/CLAUDE.md`.

Built: `golang/implementation/{mod,funcs,local,msets,fingerprint,unify}.rs`, `serve/implementation.rs`. Helpers: `location::of_name`, `builtin::type_spec`, `checking::pkg_of`, `Typed::pkg_of`, `Typed::store_mut`, typecheck `Pass::new`. msets search can serve method references (8 marker tests) with Relation SUPERTYPE|SUBTYPE.

gopls fact: at `func` of a method whose signature an interface method has, gopls fails "start: pos 0 is not in range [N:M] of file X" (interface method FuncType has no Func pos); rgopls refuses with ODD; the seed test rewrites that error (`placed_as_refused`).

Recorder: groups `implemented` (seeds) and `implacross` (two packages, implAcross + implLib); random via definedSession with implKinds added to texts (source 16, kind 18). Keep test .tsv under 1 MB: split groups.

Traps:
- Do NOT record random sessions while break rounds/benchmarks run: the replay loses step (157 of 5,000 sessions did).
- Replay cleanup can race (remove_dir_all "Directory not empty") once; rerun.
- Known gap (server, not this slice): after opening a Go file the go command does not list (d_test.go without the tested listing), rgopls's graph keeps only lib and unsafe; 3 random answers differ.
- verify drive: gopls logs an extra "tidy: diagnosing go.mod ... stand-in has no mod" here; answers equal.
Next: rename (32 tests), then method references.
