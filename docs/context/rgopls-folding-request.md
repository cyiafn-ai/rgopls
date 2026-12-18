---
name: rgopls folding range request and file lookup
description: Read before adding another request about a file to the server, or touching serve/lookup.rs or the folded recorder group
---

Lead thread. PR 104 (branch `claude/folding-request-17968505209519`; merge state in port-progress.md). Rules are in `crates/rgopls/src/serve/CLAUDE.md` ("Questions about a file"); this note keeps what is not there.

Built: `serve/lookup.rs` (`view_of` = gopls `SnapshotOf`, `file_of` = `FileOf`, `asked` = `file_of` after `round::step_due`), `serve/folding.rs` (`ranges`, `written`), `Ability::LineFoldingOnly`, `Overlay::lines`, `golang::File::with_lines`, `changed::known`. A new request about a file calls `lookup::asked(server, uri)?` first and then reads the text as `folding.rs` does.

gopls facts (v0.24.0), beyond the CLAUDE.md:
- On 64-bit `ParseGo` goes through the parse cache, so `cannot parse non-Go file` is never reached for this request: a `.txt` opened as `go` folds. An older note said the opposite.
- `SnapshotOf` cleans the URI to find the view, but `ReadFile` stores the handle under the URI as written. A file asked about and then opened under the same URI is not new to the view (heads compared with the disk). Under another URI of the same file it is new, and packages that lack an import are asked for again.
- The fallback loop stops at the first view that holds a real package of the file. Later views are not awaited. A `command-line-arguments` package listed by a workspace load is not standalone and does not stop the loop.
- An AdHoc view is relevant only to files in its own directory, so a file below it falls to the first view.
- gopls watches directories one by one only for `clientInfo.name` "Visual Studio Code". A file a view read adds its cleaned directory to the next registration if it is in the view's folder.
- A saved `go.mod` triggers the govulncheck `window/showMessageRequest`, which blocks a recorded session. To get an unloaded view, open `two/in/go.sum` exactly as on disk with `diagnosticsDelay` 1h.
- gopls counts every load, also a silent one, so load numbers show whether a diagnosis step ran before a request.

Recorder: group `folded` (`dump/folded.go`, 20 seeds, `record.sh folded` for 5,000 random sessions, 16 minutes, output only at the end). Seeds 0-indexed in `/tmp/b2/seed.py`.

Lessons:
- The break round found four real gaps that 5,015 agreeing random sessions hid: unclean URI across folders, a file no view covers, a made-up package, asked-then-opened. Each got a seed, and the last one was a real difference (`was.seen` ignored files a view was asked about).
- A replay of 12,458 sessions showed 40 differences on a busy machine and the usual 8 on a quiet one. Before blaming a change, replay in parts with the test binary: `split -l 300 -d -a 3`, then `RGOPLS_SESSIONS=part <target>/release/build/rgopls/*/out/rgopls-* sessions_agree` from `crates/rgopls`.
- About 1 recorded session in 5,000 differs between two gopls runs. Record twice and compare before reading a single difference.
- The first benchmark edited the wrong lines and broke the file: 990 of 1,000 answers were `null`. The printed range count per answer showed it. Print the work count.
- After a worker restart `target/release/deps` was gone: test binaries are under `target/release/build/rgopls/<hash>/out/`.

Measured (median of five runs of 200 changes, change to answer over a pipe, rgopls against gopls): 2,000 functions 14.4 ms against 60.5; 100 functions 0.77 against 2.98; peak 13 MB against 225 MB. Script `/tmp/c3/fb/foldbench.py` (not in the repo). Not done: keep the parse between requests; the walking cursor in `Mapper`.

Proof: 20 seeds, 5,020 random sessions equal, 31 of 32 breaks caught (`open.disk` only skips the line-table reuse).

Next: the marker test `foldingrange` still stops at the type 1 log `checking the types of packages is not built yet`. More syntax-only requests (documentSymbol, selectionRange, formatting with `gofmt::source`) can reuse `lookup::asked`.
