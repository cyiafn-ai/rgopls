---
name: rgopls repair of broken Go files (parsego fixAST/fixSrc)
description: Read before touching golang::mend, gosyntax graft/replace, or answering requests on files with syntax errors
---

Lead thread, PR 113 (merged 2026-12-10, main b1843c1). Rules in `crates/rgopls/src/golang/mend/CLAUDE.md`; this note keeps what is not there.

Built: `gosyntax::ast::{graft, replace}` (remap.rs; `fields!` table now generates both the read visitor and the `Remap` mapper), `golang::mend::parse` -> `Mended { src, parsed, errors, fixes, stuck }`. `golang::File` always repairs; `File::broken()` is the first parse's errors, `stuck()` the tenth-round case. Selection ranges now answer broken files; refused only when stuck (gopls logs "fixSrc loop - last diff" with a unified diff, not ported) and where a node has no place (gopls's error holds a file-set base that changes per run; recorded as `error unplaced`).

Go/gopls facts:
- `safetoken.Offset` accepts pos == base+size+1 and answers size. Go's parser can end a BadExpr there (`for _, t := ran(ge ts {...}` at EOF). This was the one real bug the 30k recording found.
- Go gives a file with no package clause an `Ident` 0-0 name; the rgopls tree has `name: None`.
- parseStmt parses without AllErrors (Mode::NONE).
- Known limit: names are read from text by position, so grafts moved by fixArrayType's TrimSpace or parseStmt's clamp read wrong names (1 of 30,323 records). Fixing needs names that do not live in the source.

Recorder: group `mended` (`dump/mended.go`, 24 seeds, random seed 9, `record.sh mended`), `selection` now records broken files too. Never run record.sh while another recording runs: it rebuilds when a Go source is newer.

Proof (2026-12-10): mended 30,322 of 30,323; selection 30,399 of 30,399.

Break-round lever (reuse it): 42 breaks, the seeds caught 19. For survivors, run the 30k recordings per break with `RECORDED_SHORTEST=file` (the shortest differing record is kept); drop known-different records first or the shortest is always that one. Then shrink each by line deletion, comparing a good and a broken build of a scratch `#[test]` that dumps one file (`MEND_IN`), and add the small texts as Go seeds. 11 became 9 seeds of under 300 bytes; the gate now catches 30. The 12 survivors change no recorded answer. `sessions_agree` asserts more than 12,000 records, so on the 5,000-session `selected` file it panics with `Some(5009)` even when all agree.
Speed (pipe, change + 5 positions, 2,000 functions): broken by tree repair 1.40 ms against 4.48; by added text (two parses) 3.12 against 8.88. Script was /tmp/mb/bench.py.
