---
name: gocheck slice 14c, calls of generic functions
description: Read before slice 14d (generic receivers) or when touching targets, inference or raw_expr speed
---

Thread "Build the Go type checker", 2026-12-13, Opus 5.5 medium. PR 153, merged 2026-12-13, main 43c87c6 (`feat(gocheck): check calls of generic functions as go/types does`). After it only `import "C"`, receivers with type arguments and methods with type parameters are declined (all by syntax, `built.rs`; recorder no longer has `usesGeneric`). Design: `crates/gocheck/src/CLAUDE.md` "## Calls of generic functions"; proof, breaks, callgrind: `crates/gocheck/CLAUDE.md`.

Files: `src/funcinst.rs` (funcInst, reverse inference, instantiate_signature), `src/funcargs.rs` (middle of Go's `arguments`: renaming generic args, infer, report), `instances.rs` `make_instance` shared by types and signatures, `Delayed::Signature`. gotypes: `TypeParam::checked`, `Compare::quiet`, `rename_tparams`, `substitute`, `is_parameterized`, `resolved_under`.

Go facts:
- renameTParams uses NewTypeParam (no checker): the renamed bound's type set is computed without one, so in an old file no `embedding interface element` error.
- funcInst too many targs at xlist[got-1]; callExpr at xlist[want]. funcInst "cannot infer" is at the expression start, version errors at lbrack.
- Go's infer itself verifies given partial type arguments (also method constraints: "in call to m[int], P (type int) does not satisfy S"), so the delayed verify with xlist positions is not reached for partial instances.
- Renamed generic args: `f(1, g[int])` with `g[P any, Q ~[]P]` gives "cannot infer Q" (core type of a renamed bound not used).
- mono weight 0 when the type is the type argument itself.

Traps:
- In `rename_generic_args` `tparams` holds only the arguments' type parameters; `targs` starts with the callee's. I once "simplified" the callee offset away and broke a hand package: keep it.
- Perf: first count +1..+6% on old cases. Fixed by `Desc` (words written for errors only, `Text(&&str)` for the variant-size lint), `Aim` (type + desc; only a generic function asks `new_target`), `ask_target` for the plain question, `targeted_expr` so `raw_expr` keeps its old signature. Left +0.5..+3.1%: lost inlining of record/expr_internal; #[inline] hints do nothing under fat LTO.
- `pkill -f a_recorded_file` also kills the break runner's tests: kill by script name.
- Break lines that occur twice: apply by line number (big30.py picks the nearest equal line).

Numbers: 1,315,905 records seeds 1-5 agree; unbuilt 89,288 (was 99,637). Gate 3,195 hand records (1,593 packages at two versions + 9 versioned) + 1,200 random. Breaks 358 on the fixed code: 200 fail, 120 no compile, 37 survive (see crate CLAUDE.md). Verify drives: 7 of 7 same as gopls.

Next: 14d generic receivers (and Go 1.27 generic methods), then `IgnoreFuncBodies` for the server.
