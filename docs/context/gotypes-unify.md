---
name: gotypes unification
description: Read before using the Unifier of gotypes, building inference on it, or chasing lost inlining
---

Thread "Build Go constants and checker types", 2026-12-09. PR 74 on `crates/gotypes` (Go's `unify.go`; merged 2026-12-09, main ad6ebfc; the lead thread was told). The crate's `CLAUDE.md` (numbers, benchmark rows, break tally) and `src/CLAUDE.md` ("Unification", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `Unifier::new(store, &tparams, &targs: &[Option<TypeId>], interfaces: bool)`, then `unify(x: Option<TypeId>, y: Option<TypeId>, Mode) -> bool` pair after pair; `at(tparam)`, `joined(x, y)`, `unknowns()`, `broken()` (Go panicked). `Mode::{Inexact, Assign, Exact, AssignExact}` are Go's two bits.
- It reads `&Store`. On a store with instances make it and ask all pairs inside `settled` (or loop `fulfil`): what it found is not kept across a question that failed.
- Inside the crate: `Unifier::nify(x, y, mode, around)`, `unifyfaces::{exactly, loosely, has_methods}`, `Bindings`, and in `identical.rs` `Pair`, `of_elements`, `matching_fields`, `same_origin`.

Recorder:
- Record `unify`: program ends in `nify:T:A:I:MODES` (T bound type parameters lowest, A type arguments, I interface inference, one pair per digit of MODES). Answer `t`/`f` per pair, then ` NAME=TYPE@FIRST` per type parameter, ` ?N` unknowns, or `panic`. `tools/gofixtures/unify.go`, random stream 33, `-gate unify > src/tests/unify.tsv` is the sixth gate file (3,607 records, 796,129 bytes).
- Word `settype` gives a variable its type after the interface around it was made (linkname to `(*object).setType`): the way to an interface inside itself. Helpers `inItself`, `inEachOther`, `throughParam`, `throughStruct`, `throughMethod`.
- Pieces are loaded by `load:N` (1 to 21, P Q R are 10 to 12); `uni(last, types...)` and `uniAfter(setup, last, types...)` write a program. `NewStruct` panics for two fields of one name.

Inference was built on it in PR 77: see gotypes-infer.md. How the recorder reaches `(*Checker).infer`: by linkname with mirror structs for `operand` (`mode_` byte, `expr`, `typ_`, `val`, `id`) and `error_` (`check`, `desc []{posn, msg}`, `code`, `soft`), an own type with `Pos()` for the positioner, and `desc[0].msg` for the text. An untyped nil is mode value with `Typ[UntypedNil]`; interface inference is `conf.GoVersion` below or from go1.21, so two checkers. The comparer's `ignoreInvalids` is set nowhere in go/types.

Lessons:
- A function with one caller is always put into it. A second caller in new code takes that away without touching the old code: `same_id` (+43 instructions in two interfaces compared) and `lookup::member` (+13 to +21 in lookups). `#[inline]` alone did not bring it back. What did: a small common case that goes into every caller and the rest in an `#[inline(never)]` function. `inline(always)` is refused by the lints. After adding callers of old functions, count the old cases with callgrind against main.
- The benchmark program has the same trap: a builder shared between `signature/make` and the new cases made that case read 84,000 ns for 62,000 with the crate unchanged. Keep an old case's code as it is and give the new case its own type.
- The guard's duplicate check fires on about 100 tokens of equal match arms across two files (the kinds of type in `identical.rs` and `unify.rs`), and on a copied builder in `examples/`. Run `cargo xtask guard` before the long break rounds, not after.
- Three entries of the manual break list with one old string are three breaks: number them before reading "SURVIVED".
- Breaks by hand found what one-line breaks cannot: a lost `around` (pair stack) needs a cycle through the core type of a type parameter, and a struct that embeds a type with a method, to show.
