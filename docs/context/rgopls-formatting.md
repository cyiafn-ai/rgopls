---
name: rgopls formatting and godiff
description: Read before touching godiff, serve/format.rs, gofmt errors, or the formatted recorder group
---

Lead thread, branch `formatting` locally, pushed as the PR after 117 (merge state in port-progress.md). Rules in `crates/godiff/CLAUDE.md`, `crates/rgopls/src/serve/CLAUDE.md` ("Questions about a file").

Built: crate `godiff` (x/tools internal/diff + lcs, step for step: 50 steps from each end, rune path for non-ASCII with Go's offset quirk: an invalid byte counts 3). `gofmt::FormatError::Syntax(String)` is now Go's ErrorList text. `serve/format.rs` answers `textDocument/formatting`; `golang::File::given()` is the text before mending; `lookup::parse_go` is ParseGo alone.

gopls facts (v0.24.0):
- Broken Go file: format.Source on the given text, diffed against pgf.Src (mended). format.Source only succeeds on a broken file without package clause, and then mending changes nothing, so given vs src never shows (break survivor).
- Invalid UTF-8 in a Go file is a syntax error, so the offset quirk shows only in go.mod/go.work on disk (LSP texts are JSON, always UTF-8). Seed: `fold/testdata/go.mod` in both furnish tables.
- go.mod/go.work: parse error text is the answer (`<path>:<line>: msg`), any other kind `null`, no edits `[]`.
- gofumpt: gopls runs it on clean files; rgopls refuses (`rgopls: formatting with gofumpt is not built yet`), tested by `formatting_with_gofumpt_is_refused` (edits the last seed's input).
- Opening a go.work whose `use` lists missing dirs in a fold view makes rgopls hang ("nothing came", server did not end) after `views made for open files are not built yet`. Pre-existing, not fixed; recorder avoids it.

Recorder: group `formatted` (`dump/formatted.go`, kind 11, rand source 9; `record.sh formatted`, ~18 min). godiff: `crates/godiff/tools/gofixtures` (-seeds, -n).

Random sessions: 4,301 of 4,306 equal (5 differ only in when a diagnosis load runs); 703 that opened go.work with other text stall in rgopls (each costs ~10 s in replay), so the recorder no longer opens go.work. A diff tool for sessions: a scratch test in seeds.rs that writes `answer(input)` per record, then a Python Go-unquote and difflib (rebuild as needed).
Proof (2026-12-11): godiff 100,000 random pairs equal; breaks 24 of 30 by seeds, 6 survivors change nothing in 300,000 pairs (a differential fuzz of good vs broken build in /tmp/fz found the 7th). Request: 9 seeds equal, breaks 8 of 9.
Speed: diff of 112 kB file 0.58 ms vs Go 1.23; keystroke + format 100 functions 0.33 vs 1.56 ms, 2,000 functions 5.9 vs 12.2 (bench /tmp/fb/bench.py). gofmt::source reparses; reusing the File's tree would save a parse.
