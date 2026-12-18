---
name: rgopls rename of methods
description: Read before touching rename/methods.rs, rename/satisfy/ or the next rename slice
---

Lead thread, 2026-12-16. Slice 3 = PR 168 (methods: gopls checkMethod + x/tools refactor/satisfy). Marker 114 (31 of 35 rename tests; left: func signature, packagedecl, prepare needs Completion, recv needs views for open files).

Built: `rename/methods.rs` (free fns: multiple_inherent_impl forbids another impl block), `rename/satisfy/{mod,stmts,literals,types}.rs`, `Renamer.change_methods`, `Package.flaw` (serve picks first parsed file with errors, else unit of first type error). Doc links `[T.M]`/`[*pkg.T.M]`: receiver base Named, exported, package level, not interface (`edits::receiver_link`). objectpath: origin method of a generic type encodes via the origin Named; decoder has the `r` step.

gopls facts:
- satisfy constraints are a Go map: which conflict is reported and the order of "in named interface type" blocks change run to run. Whether a conflict exists does not (memoized). Test `renames.rs` sorts those blocks and judges "no longer assignable"/"invoked via interface" frames loose.
- satisfy errors "renaming X to Y not possible because F in P has errors" if any package checked has parse or type errors. The defs folder's d.go and the refs folder's r.go/s.go have type errors on disk: seeds open them clean ("package def\n", "package ref\n").

Seeds: `renamedm`, `renamedmx` (Size), `renamedmc` (Close), `renamedmb` (broken), `renamedms` (one constraint kind per type + doc links + Big), `renamedma` (refs, Greet in lib used via mid in top, with and without `var _ Greeter`). Recorder `dump/renamedm.go`.

Proof: random 5,000: 62,685 same, 854 refused, 2 differ (gopls names d_test.go as flaw when d_test.go has a broken package clause, rgopls names d.go: graph gap). Breaks 45/60, 14 equivalent. Bench (/tmp/rn/bench_rename.py cases 8-10): interface method 20 files 5.07 vs 28.32 ms, exported method 40 importers 1.65 vs 30.50, 2,000 funcs 6.88 vs 43.08.

Marker test locally needs go1.27 first in PATH (the gate does it): PATH=/root/go/pkg/mod/golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64/bin:$PATH.

Next: package rename (file moves), then ChangeSignature.

Slice 4 = PR 169, package rename (2026-12-16): `serve/rename/package/{mod,check,clauses,files}.rs`, `golang/rename/imports.rs` (`imported`, free name new/new1..), `written::Operation`. gopls facts: AllMetadata awaits the workspace load (`diagnose::await_loaded` before walking the graph; a new unlisted file makes packages stale, seed id 63-64 shows it). Resource ops come after edits; recorder `sortedChanges` keeps them last (renamedg/gx/gu re-recorded). Seeds `renamedp` (folder `moves`, tests furnish it via `tests/moves.rs`; `dump -files` writes folders). packagedecl marker test still fails: "views made for open files are not built yet". Random 5,000: ~420 package answers now equal, 2 differ (d_test gap). Breaks 38/49. Bench cases 11-13: 40 importers 4.19 vs 33.81 ms. Verify `lsp-same.sh` now sorts documentChanges by URI (gopls map order). Scratch replay test kept at /tmp/rn/scratch_random.rs (RGOPLS_RN=file; split into chunks to see all diffs, the report shows only SHOWN records per thread).

Next: ChangeSignature (rename at `func`), or views for open files (unblocks packagedecl and recv).
