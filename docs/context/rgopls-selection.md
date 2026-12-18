---
name: rgopls selection ranges and the enclosing path
description: Read before using golang::enclosing, touching selectionRange, or porting gopls's parse mending
---

PR 108 (merge state in port-progress.md). Rules are in `crates/rgopls/src/golang/CLAUDE.md` and `serve/CLAUDE.md`; this note keeps what is not there.

gopls and Go facts (v0.24.0, go1.27):
- Go 1.27 encoding/json refuses nesting over 10,000. jsonrpc2 then sends no reply and logs type 1 `jsonrpc2 async message delivery failed: exceeded max depth` (result depth > 10,000), or a longer `marshaling message: ... *jsontext.Value: exceeded max depth` text at exactly 10,000 (the response wrapper adds a level). `jsonrpc::Queue::finish` does this for every request now. A selection path of n nodes has result depth n+3.
- SelectionRange checks FileKind == Go, and `Snapshot.FileKind` also honours `templateExtensions` (an empty entry matches files with no extension). Error text `SelectionRange not supported for file of type <kind>`; kind names via `Kind::name`.
- The empty file is a syntax error, so gopls mends it and rgopls refuses it. NodeRange errors on mended files contain the fileset base, which changes between runs: such records cannot be compared as text.

Recorder: groups `selection`, `enclosing` (one record per text with all its parts), `selected` (sessions, kind 9). A call whose id starts with `"unanswered` is not awaited, for requests gopls never answers. `/tmp/selected5000b.rec` (without the empty text) was not finished when the PR merged.

Break round: 37 of 41 caught. Survivors (stable sort, ident length, three token-validity checks) change tokens at no position or ties among more than 12 children: no answer differs.

Measured (one-character change then 5 positions, best median of 5 runs): 100 functions 0.18 ms against 1.69; 2,000 functions 3.28 against 7.74, peak 14 MB against 149 MB. The parse is redone per request.

From a parallel rebuild (2026-12-11, not yet in serve/CLAUDE.md): gopls cancels the load of an open file without a package when the editor opens that file again before the load ends; the load keeps its number and is not logged, so the next load log is one higher than rgopls's (1 session in 2,000, both recordings). A break that swaps `lookup::asked` for `lookup::file_of` is caught by the folding seeds only about half the time, because the skipped diagnosis step is due by time.

Next (done in PR 113): port parsego `fixAST`/`fixSrc` (internal/cache/parsego/parse.go, about 800 lines), then answer broken files.
Flaky seed test `the_seeds_with_selection_ranges_get_the_answers_of_gopls` (deep.go seed): cause found and fixed in PR 136, two stand-in go commands mixed their 20 kB lines in the go log; see rgopls-highlight.md.
