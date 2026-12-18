---
name: rgopls folding ranges and gosort
description: Read before wiring textDocument/foldingRange into the server or adding another syntax-only answer
---

Lead thread. Part 1 = PR 100 (branch `claude/folding-range-179684743127114`; merge state in port-progress.md). Rules are in `crates/rgopls/src/golang/CLAUDE.md` and `crates/gosort/src/CLAUDE.md`; this note keeps what is not there.

Built: `crates/rgopls/src/golang` (`File::parse`, `folding::ranges(file, line_only) -> Vec<Fold>`), crate `gosort` (Go's `slices.SortFunc` moved out of gofmt, plus `sort_by_key`, which runs Go's steps only when two keys are equal). Part 2, the request in the server, is PR 104: see rgopls-folding-request.md.

gopls facts met in part 1:
- `safetoken.Line` is `PositionFor(pos, false)`: `//line` comments change nothing. I assumed the opposite first and 44 of 384 seeds differed.
- `safetoken.Offset` takes a place one byte past the end of the file as its end.
- The list is comments first, then nodes in `ast.Inspect` order, then `slices.SortFunc` by start. Ties exist (raw string after an opening bracket, a clause colon or `import (`), so the unstable sort shows.
- No record makes gopls panic here.

Lessons:
- Go's pdqsort order of equal elements is observable, but with no equal keys any sort gives Go's answer. That cut a fold of 2,000 functions from 43.9 to 28.6 million instructions.
- A stable sort differed on 292 of 30,384 random records and on no seed: comments plus more than twelve ranges with a tie are needed. Seeds have it now.
- Five of gopls's defensive checks changed no answer and were deleted after a break round showed it.
- gofmt's recorder output had drifted (4 records for a test file another thread added to `third_party`): take the recorder's fresh output when it differs before your change.
- clippy here refuses `_ =>` arms on enums (`wildcard_enum_match_arm`), `drain(..).rev()` (`iter_with_drain`), partly public fields, a long first doc paragraph: use `if let` chains and accessors.
- Break tools: `/tmp/f1/drive.py N 2` with `breaks.py`; 42 breaks run in 100 s on two warm trees. Rewrite the break list after a lint rewrite: every old text changed.

Recorder: `record.sh folding` (30,000 edited files, a new snapshot every 2,000; `cache/rgopls_parse.go` gives a snapshot that can only parse), seeds with `dump -folding=0`. `dump/bench.go` times gopls on the texts `examples/folding.rs` uses.

Measured (lowest median of five, µs, rgopls against gopls): parse and fold 100 functions 304 against 1,309; fold alone 103 against 356; 2,000 functions 7,468 against 33,314 and 2,395 against 10,827. Next speed step not done: 11.2 of the 28.6 million instructions are 48,002 line and column lookups by binary search in `Mapper`; ranges come in order, so a walking cursor would do. Memory not measured.
