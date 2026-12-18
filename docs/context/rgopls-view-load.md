---
name: rgopls views in the session and the failed load (slice 5b part 2b)
description: Read before touching views in the server, the load, watched directories, or recording sessions with a go that answers
---

Lead thread. B1 = PR 70 (merged 2026-12-09, main 22ac06d, plan doc at rev 167). Marker tests now get a view and fail at the first question (`rgopls: the method "Hover" is not built yet`). Proof: 12,285 recorded sessions agree (1,277 with a view), seeds `loads.tsv` 58 and `kept.tsv` 26, 109 of 115 breaks caught (the 6 others touch views of open files: `port`, env overlay, `views::relevant` in `rendered`). Measured with `/tmp/p2/bench/run2.py` (20 module folders, stand-in go that fails the list, input kept open until the shutdown answer): 5.5 to 5.8 ms a folder against 6.0 to 6.5 for gopls; six starts of the stand-in a folder bound both.

Plan (lead's, not confirmed by the owner): B1 this PR (views of folders at initialize/initialized/didChangeWorkspaceFolders adds, load that fails or lists nothing, watched files). B2 file events with views (`go/packages.Load #2` `file=`, `MetadataForFile`, orphaned files). B3 folder removal and settings changes with views. B4 loads that succeed (canned `go list -json`, then golist). Each not-built case logs type 1 `rgopls: ... is not built yet` (list in serve/CLAUDE.md "Differences").

Code (crates/rgopls/src): `load/` (the commands of a load), `serve/view.rs` (`View`, `create` = NewView, `place` = the URI gopls remembers a folder by), `serve/loading.rs` (`first`: query, env, logs), `serve/diagnose.rs` (`first -> Diagnosis { report, read }`), `serve/diagnostics.rs` (per-view store), `serve/watch.rs` (`update` = updateWatchedDirectories), `serve/folders.rs` (`add`, `load_view`).

gopls facts (v0.24.0), beyond what serve/CLAUDE.md "Folders with a view" says:
- `addFolders`: per folder addView (config ask, go env/tags/version, NewView), load and diagnosis in goroutines; then waits for all loads, then `updateWatchedDirectories`. The diagnosis of the last view races with that registration.
- Final `updateDiagnostics` reads every URI of the diagnostics store for the diagnosed snapshot, so the view then "knows" their directories and parents (`addKnownSubdirs`, only matters with `subdirWatchPatterns` on or VS Code). The work diagnosis reads the `go.mod` of every `use` of the view's go.work, also for an AdHoc view (GOWORK=off or GO111MODULE=off still finds go.work).
- `HasView(uri)` cleans the URI; an empty URI cleans to the cwd of gopls. So a folder without a path is "already added" once the cwd has a view.
- Same folder twice in one didChangeWorkspaceFolders: the second asks configuration and runs the three go commands again, then ErrViewExists (work left unended, no failure counted).
- `locateTemplateFiles` walks the folder; failure logs type 1 `searching for template files failed: <err>`.
- `view.Env()` = os env + setting env + `GO111MODULE=<go env value or auto>` + overlay; Go sets `PWD=<Dir>` for a child with Dir, so the recorder's gopls has `PWD=ws`.

Recorder/test lessons:
- A race inside gopls cannot be compared: keep random sessions clear of it by construction (`loadSession`: half watch no directory by itself, half use `loadApart` folders whose views do not hold each other's files) and pin the stable part with a seed (view before the last). Record a new seed 6 times and compare checksums before committing it.
- The Rust player must wait for the server before closing a session (`Session::settle`: an unknown request, answered in turn), else trailing go commands are cut off. Not when the server waits for an answer or after raw bytes.
- A folder without a path with subdir patterns watches every parent directory, including the recorder's temp dir, which the test cannot reproduce: not in random sessions.
- To see all differing records set `SHOWN` in `crates/recorded/src/lib.rs` to 50 for a run, then `git checkout` it.
- Both servers stop when the input ends, mid-answer too: a client that sends everything and closes gets the initialize result at most. Time or drive a session with the input kept open until the last answer. `lsp.sh` pauses 0.2 s a message, so a slow start on a busy machine gives an empty answer once in a while (rerun, or a longer `LSP_PAUSE`).
- Never start the recorder under `nohup`: children of gopls then ignore SIGHUP and `kill -1 $$` stand-ins differ.
- A killed test run once left a symlink in a scratch directory, and a later process with the same pid wrote a script through it onto `/usr/bin/printenv` (restored from the coreutils package). `recorded::scratch` now only hands out a directory it made, `recorded::program` removes what is at the path first. Kill test binaries with care and clear `/tmp/rgopls-*` afterwards.
- Run `cargo xtask check` early, not only at the end: this change met `create_dir` (use `DirBuilder::new().create` where the directory must be new), `type_complexity` on any tuple in a type position, `case_sensitive_file_extension_comparisons` (`strip_suffix(".go").is_some()` where Go is case-sensitive), `unnecessary_wraps` in test helpers, `needless_for_each`, and rustfmt wraps at 100 columns.
- Recording 12,000 sessions takes 22 minutes: run the dump directly (`/tmp/rgopls-record/dump -gopls /tmp/rgopls-record/gopls -sessions=12000 > FILE`), output appears only at the end, no cargo meanwhile.
