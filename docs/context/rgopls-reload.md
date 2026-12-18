---
name: rgopls reload of stale packages (C2b-2)
description: Read before touching Packages::stale, changed.rs or files that change on disk; gopls facts and recorder lessons of PR 97
---

Lead thread. C2b-2 = PR 97 (branch `claude/packages-reloaded-179683927212606`; merge state in port-progress.md). Rules are in `crates/rgopls/src/serve/CLAUDE.md`; this note keeps what is not there.

Built: `Packages::stale` and `lose` (drop a changed package and its importers, keep the paths to ask again), `diagnose::await_loaded` (reload with a sorted query, `GOPROXY=off`; AdHoc asks `./` and never clears), `changed.rs` (`OnDisk { Apart, Changed, Held }`, `Presence { There, Came, Gone }`, `is_new`, `reloads`), `Overlay::equals`. The UNSETTLED log is gone. Tests: `serve/tests/stale.rs`, seeds `reloaded.tsv` (25), stand-in go answers from a file `again` when it exists.

gopls facts (v0.24.0):
- With `diagnosticsDelay` 0 there is no fast pass: reload first, then `file=` for orphans. With a delay the changed file is asked first, but not a file the go command ignores (`_x/a.go`) or an unloadable one.
- `anyPkgFileChanged = (old == nil || !exists(old)) && exists(new)`: a file the view read while absent is new when it comes back, any file name.
- `changedOnDisk`: new must equal the disk; old nil or absent decides by existence, else by identity. So a saved overlay that closes is compared with the disk by text, and a `go.sum` opened exactly as on disk reinitializes a view that has not read it.
- `fileMap` deletes changed files that do not exist, but a later read stores a handle of the absent file.
- Session overlays are walked in Go map order: two orphan files in one diagnosis (after a reinit, or AdHoc with a stale package) are asked in an order that differs per run. The random generator keeps such sessions to one Go file; documented Difference.
- gopls sets `needsDiagnosis` when metadata is deleted and when a file opens or closes.

For whoever builds files that change on disk: gopls diagnoses a view that lost packages, and a `.go` file absent before and after counts as a lost import. `changed::apply` dropped the `lost ||` turn condition because no editor-only session shows it (a break survived): put it back then, with a seed.

Recorder lessons:
- No cargo, no break rounds while a recording runs: gopls misses the settle lull (200 ms + delay) under load and records flake (1 in 4,000, and 12 instead of 8 older differences).
- The first recording after a machine restart can differ: record seeds several times and compare md5.
- The replay shows only the first difference: `split -l 300 -d` the file to find all.
- A benchmark must wait for the load log lines, not for the version publish, and put a spare change before the timed plain change.

Proof: 25 seeds, 4,030 random sessions equal, older 12,458 differ in 8 as before, 55 of 56 breaks caught (`round.loaded`: a view made anew has no stale packages). Measured (median of 5, stand-in go, 200 packages): reload of one package 19.9 ms against 25.0, of all 200 34.7 against 41.2, plain change 76 µs against 813, peak 15 MB against 130 or more.

Next: `textDocument/foldingRange` and the first names in `passing.txt` (blocked on the type-check log and on the owner's unanswered card about fetching Go 1.27 in the gate), then `golist` in the server (pass `proxy`, GOPATH).
