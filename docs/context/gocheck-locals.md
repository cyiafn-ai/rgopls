---
name: gocheck slice 11b-4, local type declarations
description: Read before slice 12 (control flow); local types design, the split random gate file, bench module
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. PR 126 (`feat(gocheck): check local type declarations as go/types does`). Design: `crates/gocheck/src/CLAUDE.md` ("Local types").

Code: `local.rs::local_type` declares at the name pos, pushes a `Decl` (push_decl, after the package decls) and runs `type_decl` between `on_path(true/false)` (both now pub in decl.rs). Deps from a function to a local type are harmless (a local type has no deps; the type node is a sink), so no guard.

Gate: `src/tests/random.tsv` passed 1 MB, so it is split: `-gate random > /tmp/random.tsv; head -600 > random.tsv; tail -n +601 > random2.tsv`; `recorded.rs` reads both. Hand gate 2,100 lines (1,050 packages). Bench: function cases moved to `examples/bench/funcs.rs` (main.rs was at 500 lines); `/tmp/cg/mk.py` copies funcs.rs into the callgrind crate.

Proof: all 1,310,500 records seeds 1-5 agree, about 220,000 with local types; breaks 13 -> 1 harmless; check/locals 4.7 ms vs 31.1 ms; old cases within ±0.15% instructions.
Recorder binary for this slice: /tmp/gocheck-rec19; records /tmp/s17/r1..r5.tsv (lost with the container).
