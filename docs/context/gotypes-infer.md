---
name: gotypes inference of type arguments
description: Read before using infer of gotypes, building the checker's calls on it, or changing Subst
---

Thread "Build Go constants and checker types", 2026-12-09. PR 77 on `crates/gotypes` (Go's `infer.go`; merged 2026-12-09, main ababf75; the lead thread was told). The crate's `CLAUDE.md` (numbers, benchmark rows, break tally) and `src/CLAUDE.md` ("Inference", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `infer(&mut store, ctxt: Option<CtxId>, &Call { tparams, targs: &[Option<TypeId>], params, args: &[Argument { typ, kind: ArgumentKind::{Invalid, Value, Other} }], interfaces }) -> Option<Inferred>`. `None` is Go's panic. `Inferred = Result<Vec<TypeId>, Uninferred>`.
- `Uninferred::text(store, &Wording { qualifier: Qualifier::Name(pkg), tparams, detail, reverse })`: `detail` is the argument's expression for a mismatch and the position for an unknown type parameter. There is no `ExprString` yet, the caller writes it.
- Go's caller renames the type parameters first (`renameTParams`) and handles generic function arguments (`funcInst`, `reverse`): not built, that is the checker's call code.
- Inside the crate: `Subst::of(store, pairs, expanding, ctxt)`, `.for_call(tparams)` (identity entries without a list, interfaces without a type set at once), `parameterized(cx, &mut Met, tparams, typ)`, `kill_cycles`, `inside::{any_inside, is_leaf, typ_of, type_args}`, `Nesting::clear`, trait `missing::Judge`.

Recorder:
- Record `infer`: program ends in `fer:T:A:I:R:KINDS` (T type parameters lowest, A type arguments, I interface inference, R reverse, then a parameter type and an argument type per digit of KINDS; the digit says how the argument is given, read its meaning in `infer.go`). Answer `ok TYPES`, `none`, `err TEXT`, `panic`, `skipped` (map order decides). `tools/gofixtures/infer.go`, `-gate infer > src/tests/infer.tsv` is the seventh gate file (1,687 records, 565,435 bytes).
- Helpers: `inf(setup, last, types...)`, `bound(n, constraint)`, `only(words, tilde)`, `funcOf(param, result)`, constants `intP`, `intQ`, `intR`, `getP`, `getQ`, `getsQ`, `genericQ`, `plainP`, `typeless`. A type parameter can be bound to one generic function type only (`NewSignatureType` panics): `load:9` (H) is free unless piece 19 is loaded.
- To try candidate programs against Go and Rust without touching the gate: patch `writtenInfer` in a copy, build, `-gate infer`, diff against `src/tests/infer.tsv`, run `GOTYPES_FIXTURES=<the new lines> cargo test -p gotypes --lib a_recorded_file` (script was `/tmp/cand/run.sh`, lost with the container).
- A full recording (`-n 300000`) takes 2 minutes and 1.8 GB.

Lessons:
- Random calls did not find two real differences; trying to close surviving breaks did. (1) Go's `subst` takes a generic function type for the one being instantiated when its first own type parameter is a key of the map, and the map of `infer` has every type parameter: an empty pair list is not the same as identity pairs. (2) With a checker Go's `subst` does not compute the type set of an interface it makes; only a substitution without a checker (`Instantiate`) does. The recorder calls `(*Checker).infer`, so inference must not fail there.
- A check that survives every break may guard a real case: before calling it dead, ask what the code after it would do differently and build that input. The `settled` in the last look needed a generic interface that does not use its type parameter (`GJ[H any] interface{ M() }`) in a struct behind a field with a type parameter.
- `#[inline]` on a function with two callers did not put it back into the hot one (`Qualifier::prefix`, +12 instructions in the text of a defined type). Accepted and written down.
- Allocation counts from callgrind: sum `calls=` after `cfn=... malloc` lines, minus a run with 0 rounds (`/tmp/allocs.py`, lost with the container).
- Benchmarks must do equal work: Go's inference writes its error, so the failing case writes the text on the Rust side too.

Next: the checker itself (expressions, calls with `infer`, statements, declarations). It needs `ExprString`, operands, and Go's error codes.
