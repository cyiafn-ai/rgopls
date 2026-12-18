---
name: rgopls file events with views (slice 5b part 3, "B2")
description: Read before working on didOpen/didChange/didSave/didClose in a session with views, or the diagnosis after a change
---

Lead thread. B2 = PR 75 (merged 2026-12-09, main 06f5207, plan doc at rev 181). What gopls does is in `crates/rgopls/src/serve/CLAUDE.md` "Files in a session with views"; this note keeps what is not there.

Built: open, change, save, close with views whose loads fail; `diagnosticsDelay`; `diagnosticsTrigger: Save`; the work `Error loading workspace`; files without a package; reinit rules (go.mod, go.sum, `/vendor/modules.txt`); standalone files; ignored files; `-overlay`. Not built, each logs `rgopls: ... is not built yet`: `didChangeWatchedFiles` with views, views made or dropped for open files, orphaned files in a view that loaded, a save while a view has `workspaceFiles` (needs gopls's glob, `internal/test/integration/fake/glob`, 349 lines). A saved readable go.mod meets gopls's vulncheck prompt, not built either.

Design (lead's, not confirmed by the owner): the diagnosis after a change is a `Round` (`serve/round.rs`) stepped on the work thread; requests go first, a new change gives the round up, `shutdown` drops it. A request that waits for the editor steps the round meanwhile (`Link::ask_while` + `round::step_due`).

gopls facts found (v0.24.0), beyond the earlier list in serve/CLAUDE.md:
- `invalidateViewLocked` calls `prevSnapshot.AwaitInitialized` before it clones: a view that is to be loaded anew is loaded at the next change, under the old snapshot number, before the change is taken (`changed::apply` calls `diagnose::await_loaded` first, unless `Session::refused`). Only shows when a change comes faster than the diagnosis, so no random session had it (the recorder waits the delay).
- `didChange` ends with `warnAboutModifyingGeneratedFiles`, whose `SnapshotOf` loads every view when the file has no view.
- `shutdown` cancels the diagnosis, then `Session.Shutdown` waits for every snapshot to be released. A diagnosis blocked in `window/workDoneProgress/create` for the status work holds one, so shutdown waits for the editor's answer and the work begins first (`status::settle`).
- A view of one directory (AdHoc) has only the files directly in its directory.
- `diagnoseChangedFiles` runs only with a delay above zero; a view without changed files waits the delay too.
- `isStandaloneFile` is three-valued; `go.work.sum` counts only when go.work is in `/`.
- go/packages turns `file=<path>` into two `go list` runs: the directory, then the file.
- Races: two views loading at once (log order), two open orphan files after a reinit.

Recorder: `files.go` 35 seeds, `asked.go` 20 seeds; a `diagnosticsDelay` of a minute or more is not waited for, so `1h` seeds record what happens before the whole diagnosis: the best tool for pinning the fast stage, the wait, and what the next change does. Record a group 6 times and compare md5.

Proof: 12,426 of 12,427 recorded sessions agree (the other is the two-view race). 130 breaks: 105 caught by committed tests, 3 were dead code. Left: 7 equivalent, 4 need watched files or go.work.sum in `/`, 9 need two views loading at once (`needs` after reinit, `view.parses`, undiagnosed bookkeeping, orphans `await_loaded` per view, work end while the request is held, a closed URI that is a directory), 2 caught only by the replay.

Lessons:
- The seeds, not the 12,000 random sessions, found both real differences. Write a seed for each surviving break before trusting "N agree".
- `sessions_agree` asserts more than 12,000 records, so a filtered recording always fails: judge by "records differ" in the output. Always run a control break that changes nothing.
- A break runner on a copy of the repo with its own `CARGO_TARGET_DIR` lets work go on meanwhile.
- `sed 's/Ok(20)/Ok(22)/'` on seeds.rs hits another group's count: edit by the file name beside it.
- A slow editor is tested in `tests/views.rs` (`an_editor_that_is_slow_to_make_a_token_is_waited_for`): sleep 50 ms before answering, assert order. The recorded player answers at once and cannot show such differences.
- Never print a failing session test's output: `/tmp/b2/diff.py <out>`, `/tmp/b2/seed.py <tsv> <N>`; explorer `/tmp/b2/explore.py <server> <steps.json>` with `ANSWER_AFTER=0.5`.
- Measured (bench in `/tmp/b2/bench2.py`, 20,000-line file, stand-in go): open 14.8 ms against 19.3 for gopls, change to diagnostics 75 µs against 25.6 ms, peak 19 MB against 271 MB.
