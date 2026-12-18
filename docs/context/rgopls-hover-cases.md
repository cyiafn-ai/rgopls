---
name: rgopls hover on type-switch cases and constants
description: Read before touching hover/typecase.rs, hover/constant.rs or gounicode names
---

Lead thread, 2026-12-14. PR 163 merged (main 77ca322; plan doc rev 367). Hover is now complete against the random recording: 13,437 of 13,437 gopls hovers equal (record 731 differs only in diagnostics). Marker 67 (`hover/basiclit` new). Rules and proof: `golang/CLAUDE.md`, `golang/hover/CLAUDE.md`.

What is built:
- `hover/typecase.rs` = hoverTypeCase. `Candidate = Option<Typed>` (None = nil), `Typed::{Value, Pointer}`; `Case::{Nil, Interface, Concrete}`. Pointer assignability by `gotypes::pointer_implements` (lookup with addressable=true; no pointer pushed in the shared store). A case that is a type param or has no type (checker records Basic::Invalid) stays `Unbuilt::TypeCase`.
- `hover/constant.rs` = hoverConstantExpr; `walk` ports x/tools walkStringLiteral; UnquoteChar uses the literal's own quote byte (raw strings too: `\"` in a raw string makes gopls fail "invalid syntax"). NUL means "no character": `described()` is the one place.
- `gounicode::name(ch)`: x/text v0.42.0 runenames (Unicode 17) in `src/names.bin` (425 kB), written by `tools/gennames` (`GOFLAGS=-mod=mod GOPROXY=off GOTOOLCHAIN=go1.27.0 go run . > ../../src/names.bin`), equal for all 297,334 named chars.
- gotypes: `pointer_implements`, `pointer_has`, `lacks(cx,(T,pointer),m)`, `Qualifier::Bare`. Type checker thread told.
- Seeds `hoveredcase` (4 sessions, 156 hovers) and `hoveredconst` (12 sessions, 484). Trap: long const sessions log "background refresh finished after Xms" and differ run to run; keep 4 lines per session.

Proof: 62 breaks, 52 caught, 7 dead code removed, 2 unobservable. Speed 0.40 / 2.54 ms (100 funcs), 4.78 / 24.74 (2,000). Tools in /tmp/hv (lost with container): brk13.py, bench_const.py, cmp.py, dumped.rs replay.

Marker hover tests: 19 pass, 12 fail (grep `^FAIL\thover/` in the run output). Blockers seen: exported std names (Added-in footer: hover/const), gopls analyzer diagnostics (expression: "nil dereference in type assertion", typeswitch: "unreachable case clause", generics: "unnecessary"), plus asm, linkname, doc links (comment, pointerdoclink), fileuri. Analyzers would unlock several non-hover tests too.
Next slice after hover: type definitions (PR 164, merged d29697a): see rgopls-typedef.md, which also holds the marker-test ranking and the next plan (implementation, then rename).
