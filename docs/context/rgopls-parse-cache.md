---
name: rgopls parse cache and benchmark lessons
description: Read before benchmarking a request against gopls or touching Session::go_file, golang::File, disk texts
---

Lead thread, 2026-12-13, PR 142 (`perf(rgopls): parse a Go file once for each text of it`; merged, main eba7ed1; plan doc updated).

What it is:
- `serve/parses.rs` `Parses`: one kept parse per URI, keyed by `typecheck::Stamp`, LRU, `LIMIT` 4 MiB of text (about 10 bytes of memory per byte of text kept). `Session::go_file(uri)` gets or parses; `Texts::parsed` (the type check) and `lookup::parse_go` (every request) both go through it.
- `golang::File` owns its text now (no lifetime), shared as `Arc<File>`. `File::mapped(Cow, Option<&Lines>)`.
- A disk file keeps the text read first until save, close or didChangeWatchedFiles: gopls does the same (checked with `/tmp/pc/frozen.py` and the verify drive `folding-ranges-kept`, script `lsp-rewrite.sh`). Place of an object in another file: offset of the checked text counted in `file.given()` (gopls's ObjectLocation).
- Known difference left (in `serve/CLAUDE.md`): texts read without a parse (`lookup::with_text`: header reads for import definitions and package references, `references::holds`) read the disk each time. A full fix is a store of frozen texts, which costs memory.

Benchmark lessons (Explain the Number):
- gopls has a disk cache keyed by content. A benchmark that types `it % 10` texts in turn measures that cache after ten rounds (gopls 1.35 ms where a fresh text costs 6.97). Type a text the session never had: `/tmp/rf2/bench2.py` (bench.py is the old one). The highlight and definition benchmarks before PR 142 used repeating texts too, so gopls's figures there are flattering to gopls.
- Numbers after PR 142 (ms, rgopls / gopls): parameter 100 funcs 0.24 / 1.77; 2,000 funcs 2.89 / 16.45; 20 files 2.12 / 9.91; library name after user change 0.79 / 2.39; after library change 2.56 / 6.97; again 0.58 / 0.98.
- Where rgopls still loses: a name used by 300 packages of 400 functions (6 MB of source, `bench3.py` case 6): 108 ms vs gopls 43, at 149 MB vs 690. Profile: parsing every searched file per request (the cache thrashes past LIMIT) and `External::uses`. Next step: an index of external uses per checked package, made at check time (gopls's xrefs), so a search reads no file.
- Profile with callgrind needs `CARGO_PROFILE_RELEASE_DEBUG=1 CARGO_PROFILE_RELEASE_STRIP=false` (the workspace strips symbols).

Proof recipe used: copy `/tmp/df/dumped.rs` into `serve/tests/` (add `mod dumped;`), `RGOPLS_DUMP=<recording> cargo test --release -p rgopls --lib dumped`, `cmp` the `.got` with the one from main; remove both before the commit. Clippy trap: an inherent method named like a trait method (`same_name_method`).
