---
name: rgopls views for open files
description: Read before touching serve/view.rs regroup/renew, or picking the slice after PR 170
---

Lead thread, 2026-12-16. PR 170: views for open files (gopls DidModifyFiles checkViews + UpdateFolders). Marker 124 (+10: rename/packagedecl, rename/recv, excludedfile, osarch_suffix, issue59318, modfile+workfile godebug, zeroconfig adhoc/dynamicports/nonworkspacemodule). 6 more of the 16 blocked ones need CodeAction, tidy, stdversion.

Built: `view::regroup` (folders of views deduped by Arc::ptr_eq, `chosen` = selectViewDefs with sorted open files, keep view whose folder ptr and definition equal, else made; leftovers `round::outlive`), `view::renew` shares `chosen`. `View.folder: Arc<Folder>`. changed.rs: new views await_initialized, then only snapshot += 1 (no stale/invalidate). native.rs: GOOS=windows in view vars declines golist before asking go (saved ~10 ms per open).

gopls facts:
- createView starts initialize at once: init load logged snapshot=0 before the change; the new view's snapshot is then 1 with nothing stale.
- UpdateFolders takes open files in Go map order (unsorted); DidModifyFiles sorts them.
- Concurrent view diagnoses update the shared "Error loading workspace" status in timing order; OrphanedFileDiagnostics walks overlays in map order. Random group regrouped: 4,884/5,007 equal, 77 gopls-unstable, 46 these races.

Recorder: seeds `regrouped` (dump/regrouped.go, folder moves), random source 18 kind 20 `fileSession(rng, true)` (landing loads, existing dirs only: failing loads made gopls itself unstable on 321/5,000).
Bench /tmp/cs/bench_views.py (lost): open+hover+close windows file 21.1 vs 24.2 ms (100 funcs), 24.4 vs 40.5 (2,000).
Traps: a background break run killed at its timeout left a break in the file; check the file after. Run break tools in the foreground under 600 s.

Next: ChangeSignature needs x/tools internal/refactor/inline (~6,400 Go lines), which also unlocks ~20 codeaction tests once CodeAction exists. CodeAction is the largest blocker (103).
