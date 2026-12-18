---
name: rgopls folders that go and settings that change with views (B3)
description: Read before touching folder removal, didChangeConfiguration with views, Settings equality or the token looks
---

Lead thread. B3 = PR 82 (branch `claude/view-folders-1796798712`; merge state in port-progress.md). What gopls does is in `crates/rgopls/src/serve/CLAUDE.md` ("Settings that change in a session with views", folder removal, Differences); this note keeps what is not there.

Built: `didChangeWorkspaceFolders` takes views away (`folders::remove` = gopls `RemoveView`), a view that goes while a diagnosis waits is diagnosed to the end (`round::outlive`, `present`), the first diagnosis of a view made while files are open waits for the editor's token (`serve/fresh.rs`), `didChangeConfiguration` with views (`workspace::did_change_configuration`, `renew`, `view::renew`, `round::After::Views`, `Stage::Load`). Not built, each logs `rgopls: ... is not built yet`: views made for open files (`view::FOR_FILES`), the setting `fileWatcher` (`watch::by_itself`; default `off`).

Token looks: the status owns them (`Status::Asked { looks }`, `status::due`, `status::look`); the serve loop waits until min(round due, fresh due, look); `Round::due(look)` and `Fresh::due(look)` take it. Looks: at once, then 4 ms doubling to 128 ms. A wake-up by the editor's answer would remove the delay (not planned).

gopls facts (v0.24.0):
- `DidChangeConfiguration`: session options first (`fetchFolderOptions("")`), then one `workspace/configuration` ask per distinct folder dir of the views; `reflect.DeepEqual(folder.Options, opts)`; nothing changed means return. Without the configuration capability nothing ever changes. Else `newFolder` per view (three go commands; an error is the request's error, code 0, views stay), `UpdateFolders`: new views with new ids and snapshot 0, loads started at once, old views shut down, `viewMap` NOT reset; then diagnosis of all new views, `checkViewGoVersions`; no `updateWatchedDirectories`.
- `Options.Clone` is a frob encode/decode: an empty map or slice comes out nil. `setBoolMap` and `setAnnotationMap` make a non-nil map even when empty, `env` makes its map after the object type check, `codelenses` merges. rgopls keeps this as `Settings::made` and `Settings::inherited()` is the clone.
- Stale `viewMap` after `UpdateFolders`: `viewOfLocked` hits the old shut-down view; `SnapshotOf` deletes the stale key and falls back once (`orphans::view_of` calls `Session::lose`).
- `updateCriticalErrorStatus` holds its mutex while `progress.Start` waits for the token (`context.WithoutCancel`): the work `Error loading workspace` begins when the editor answers, whatever became of the diagnosis that asked. A later diagnosis that finds it begun sends `report`.
- First diagnosis of a view made while a file is open, once the token is there: begin plus the go.mod diagnostic; nothing of the files if the session shut down, the folder went or the file changed. A change that keeps the package name brings no report; another package name is diagnosed anew.
- `OrphanedFileDiagnostics` walks a Go map of overlays: two open files without a package in a view made anew are loaded in random order (rgopls: URI order).
- Races kept out of seeds and random sessions: two views loading at once, a file opened while no folder has a view, asynchronous log messages (the recorder sorts them).

Recorder: `dump/moves.go` (`movedSession`), `dump/retuned.go` (16 seeds), `dump/taken.go` (14), `dump/changes.go` + `record.sh changes` (60,000 take 10 minutes; test `RGOPLS_CHANGES`, seeds `settings/tests/changes.tsv` 67). Stand-in field `extra`. Extra `null` answering steps in a seed are harmless.

Proof: 12,450 of 12,458 recorded sessions agree (7 map order, 1 load gopls gave up). 70 breaks, 58 caught; left: `fresh.rehold`, `remove.count`, `told.prune`, `outlive.done` (memory only), `gone.takes`, `outlive.id` (need a load that succeeds), `status.once`, `status.keepby`, `conf.once` (two views of one folder), `view.read`, `step.asked`, `warn.gone`.

Lessons:
- Breaks, not the 12,000 sessions, found the token difference: the recorded player answers at once. Slow-editor tests live in `tests/slow.rs`; a stand-in go that fails while a marker file `nogo` exists opens the window for "view made while a file is open".
- Compare two gopls recordings of the same random sessions first: 3 of 800 differed between gopls runs.
- Time 2,000 records before a long recording (30 minute background limit).
- `Settings` must stay `Clone`: Go's clone is `inherited`.
- Never `git checkout <file>` with uncommitted work in the tree: break experiments go on a copy (`shutil.copytree`, own `CARGO_TARGET_DIR`, `RUSTFLAGS=--cap-lints=warn`).
- Clippy on test code runs only in the gate: `create_dir`, `manual_assert_eq`, `needless_pass_by_ref_mut`, `missing_const_for_fn` all fired late. Run `cargo xtask check` before the long replay.
