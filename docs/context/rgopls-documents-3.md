---
name: rgopls document store, part 3 (recorder, proof, what 5b needs)
description: Read before recording sessions with files, running breaks on serve, or starting slice 5b
---

Slice 5a = PR 54 (2026-12-08). Proof: 72 seeds (47 `documents.tsv`, 25 `folders.tsv`), 12,245 recorded sessions (12,000 random, recorded twice, identical), 125 breaks, verify recipe `features/documents.md` (11 drives).

Left for 5b on purpose (written in `serve/CLAUDE.md`):
- gopls resets `viewMap` when a didChange alters the build constraints at the head of an open Go or asm file (kind from languageId, else extension; `buildConstraintFile` in cache/port.go). Not built.
- `workspace/didChangeWorkspaceFolders` is built without views (PR 57, merged 2026-12-08, main 34e9591: `folders::did_change`, `folders::listed`, `Session::forget`; 33 folder seeds, 12,260 recorded sessions, 32 breaks). gopls: removed folders first, in order; a URI not starting `file://` is passed over; the first other one ends the message, `invalid folder "<uri>": <err>` or, after `RemoveView` reset `viewMap` and logged type 1 `removing view: removed 0 views, want exactly 1` (not after shutdown), `view "<name>" for <raw uri> not found`; only then `addFolders(added)`. No state gate: it runs before `initialize` (registers watched files even with no folder) and after `shutdown`. 5b must make the removed branch really remove a view.
- The view itself: `go env`, the load (`go list` on `./... builtin` or `./ builtin`), logs `Created View (#1)` and `go/packages.Load #1`. The package loading thread builds the native loader; it was told (2026-12-08) to return raw GoFiles and CgoFiles and mark cgo packages as needing the go command for `_cgo_gotypes.go` only, because gopls loads with TypecheckCgo and checks with UsesCgo. The server will offer overlays as a reader (`Session::text(uri)` style).

Perf PR 55 (opened 2026-12-08, branch `claude/mapper-scan-1796754440`): `protocol::Lines` (line table split from `Mapper`; `of` scans 8 bytes at a time, 180 µs per MiB against 894; `replaced(content_after, start, end, new_len)` updates it after an edit), `Mapper::with_lines`, overlay keeps `lines: OnceLock<Lines>`, `Session::splice` + `Action::Edit(version, Splice)` + `Overlay::edit` make one ranged change in place; several changes in one message go to a copy (`sync::rewritten`). Measured (harness `/tmp/s5/bench/five.sh <server> <kb>`, 300 one-character changes after didOpen, lowest median of 5), before / after / gopls: 82 / 76 / 373 µs at 10 kB, 180 / 80 / 699 at 100 kB, 1,175 / 110 / 2,674 at 1 MB; peak memory 7 MB against 141 MB. The 10 kB number is the pipe round trip. Seeds are now 73 (48 documents, 25 folders).

Recorder (`crates/rgopls/tools/gofixtures/dump`): gopls runs in `<home>/ws` (placeholder `$DIR`) with `PATH=<home>/bin` (empty), files `b.txt` ("one\ntwo\n") and `sub/`. A step with `$DIR` makes the session loud (200 ms quiet wait). `ordered` sorts publishDiagnostics; `sortedFolders` sorts the lines of the folder-list message (Go map order); `settled` writes one wording for the cancelled-load coin flip. Groups `documents`, `folders` in `seedGroups`. The Rust test makes `<scratch>/ws`. `record.sh seeds` takes 40 s, 12,000 sessions 10 minutes with 8 workers. Do not run cargo while a recording runs.

Lessons:
- Never print the seed `.tsv` files with grep: lines are up to 17 kB. Run `sessions_agree_with_gopls` with `RGOPLS_SESSIONS=<tsv>` and decode the report with a script.
- A seed that tests "gopls remembers this folder" must name the folder exactly as the remembered key: `file://$DIR/` with a trailing slash never matches, and six breaks survived because of it.
- A break written as `drop(x)` often does not compile under the lints. Write breaks that keep every name used: wrap in `if cond_that_is_never_true`, `.take(0)`, swap a comparison.
- A break that only acts when PATH is set proves nothing: test sessions start with no PATH.
- go/parser without AllErrors only bails out on parser errors (not scanner errors) past ten, and a file with any error in its package clause has no name in either mode. The seed that tells the modes apart is `package a` plus 15 lines of `import 1`.
- After other threads merge, check main for a crate before keeping a helper: `gopath::clean` replaced protocol's own `clean` at rebase time.
