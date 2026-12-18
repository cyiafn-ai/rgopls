---
name: gocheck slice 14d-2, generic methods
description: Read before IgnoreFuncBodies or when touching method instances, mono canon, selections
---

Thread "Build the Go type checker", 2026-12-13, Opus 5.5 medium. PR 158, merged 2026-12-13, main 3c149f2. Proof: 1,316,425 records seeds 1-5 agree first run, unbuilt 43,911 (was 67,062). Trap: PR sat 5 h unmergeable because main moved (hovered.rs conflict) and no CI ran; after opening a PR check `mergeable` and that a gate check run exists. After it only `import "C"` is declined by syntax (plus the >12-method interface with a repeated name and non-UTF-8 tags while checking). Design: `crates/gocheck/src/CLAUDE.md` "## Generic methods".

Small slice: most was there (gotypes subst already made fresh type params for generic method signatures, unifyfaces already refused a generic method for an interface method). What it took:
- `own_type_params(check, list, Owner::Method)` in tparams.rs: `generic method requires go1.27` (Go's resolver).
- `noted_type` in funcinst.rs: Info.Instances of a method value has recv = recvold; of a method expression, recv = params[0] and params without it (Go's recordInstance, go.dev/issue/79657). Rust has no recvold: it reads the selection of the selector.
- gotypes `selection_string` writes `method expr (T) m[P any](T, x P) P` (type params before the receiver param).
- Go's `subst.check.mono.recordCanon(ftp, tp)`: gotypes `Instances::note_canon` (only with a checker at work, else a leak in the server), `mono::assign` takes `take_canons()` into `canon`. Without it `func (k K[T]) M[P any](p P) { K[P]{}.M[*T](nil) }` missed the instantiation cycle.
- Moved `valid_recv` to recv.rs (funcs.rs hit 500 lines).

Server tests now use an interface of 13 methods with a repeated name as the unchecked declaration (`seeds::unchecked(decl)`, no quotes or newlines to escape in session records); inspect.rs uses `import "C"`. Verify recipe: drive `type-errors-method`, unchecked file = the interface.

Bench `check/mtparams` 3.78 ms vs Go 26.2 ms (mk.py in /tmp/cg now reads multi-line `timed(` calls; check that every case is in the made main.rs). Callgrind old cases -0.11..+0.71%. Breaks 34: 11 caught, 22 no compile, 1 harmless (note_canon without the checker condition).
