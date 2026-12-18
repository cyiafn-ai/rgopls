---
name: gocheck slice 14d-1, receivers with type arguments
description: Read before slice 14d-2 (generic methods) or when touching recv.rs, mono canon, receiver records
---

Thread "Build the Go type checker", 2026-12-13, Opus 5.5 medium. PR 155, merged 2026-12-13, main 37355f5 (`feat(gocheck): check methods whose receivers have type arguments as go/types does`). After it only `import "C"` and methods with their own type parameters are declined (by syntax, `built.rs`; recorder `plain` in built.go).

Files: `src/recv.rs` (collect_recv, generic_recv, Unpacked = Go's unpackRecv, used by funcs.rs resolver too, record_parenthesized, not_instantiated). `mono::record_canon`, `gotypes::bind_type_params` (was private `bind`), `tparams::{declare_param pub, blank_param}`, `typexpr::generic_type`. Hand packages `tools/gofixtures/genericrecvs.go` (31, last 4 for older faults). Random: `recvArgs` in declaring.go, `genericMethod` + shared `genericRest` in genericfuncs.go. Bench `check/gmethods` (2.56 vs 31.0 ms); bench generators of groups of eight are one `grouped(&TABLE, at)` with `#` for the number (the duplicate check fired on two match-of-format functions; clippy refuses `{g}` in a plain string).

Go facts:
- unpackRecv reports "receiver type parameter X must be an identifier" (BadDecl) for every non-ident index BEFORE genericType; the stand-in `_` ident is synthetic, invisible to the walking recorder.
- Type params declared at ftyp.Pos(), base read before (so `func (T[T])` reads type T). Count mismatch: error at rbase (BadRecv), instance still made.
- cycleError's name(): ANY object whose type (unaliased) is a Named instance is written as the instance (`var f U[int]` -> "U[int]").
- Instance interfaces have no embedPos: the pre-go1.14 duplicate-method error needs a valid pos.
- recordTypeAndValue asserts const types: an untyped constant with unknown value assigned to unsafe.Pointer panics Go.
- typeWriter panics at the first cycle; Rust's hash must stop at `failed` (terms are hashed afresh and would loop).

Older faults found by seeds 3-5 (were declined before): two Rust stack overflows (typehash, type sets nested without end: `typeset::too_deep`, 100), plus the three facts above. Tools: /tmp/r14d/{bisect.sh, ddover.py, dddiff.py, ddpanic.py, cmp.py (Go -run vs Rust full diff)}; debug symbols: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_TARGET_DIR=/tmp/r14d/tgt` then gdb bt. Unquote record keys (`\"`) before reusing them. Go -run prints "panic" once, Rust nine times: same.

Numbers: 1,316,235 records agree, unbuilt 67,062 (was 89,288). Breaks 146: 69 fail, 63 no compile, 4 hang, 7 harmless left. Callgrind old cases +0.0..+0.73%. Verify 8/8.

Server: inspect.rs, hovered.rs, seeds.rs (3 refusal tests) and the verify recipe now use `func (X) m[T any]()` as the unchecked package; after 14d-2 only `import "C"` is left for that.
