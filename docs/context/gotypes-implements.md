---
name: gotypes implements, core types and validated instances
description: Read before using implements, causes, common_under or instantiate_checked of gotypes, or building unification
---

Thread "Build Go constants and checker types", 2026-12-09. PR 72 on `crates/gotypes` (merged 2026-12-09, main 48c47a9; the lead thread was told). The crate's `CLAUDE.md` (numbers, benchmark rows, break tally) and `src/CLAUDE.md` ("What implements what", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `implements(store, v, t)`, `satisfies(store, v, t)`, `assertable_to(store, v_iface, t)`: Go's API, any `TypeId` for the interface. For the checker: `unmet(store, v, t, constraint) -> Option<Unmet>` (Go's `Checker.implements`, the invalid type implements anything) and `assertion_lacks(store, v_iface, t) -> Option<Missing>` (Go's `Checker.assertableTo`).
- Texts: `unmet_cause(store, (v, t), &unmet, constraint, qualifier) -> Option<String>` is the whole error, `missing_cause(store, v, &missing, qualifier)` the part in parentheses. `None` where Go panics for the text. `func_string(store, obj, qualifier, packages)` is Go's `funcString`.
- `common_under(store, typ) -> Result<TypeId, NoCommon>`, `NoCommon::text(store, qualifier)`.
- `instantiate_checked(&mut store, ctxt, orig, &targs) -> Option<Result<TypeId, Refused>>`, `Refused::text(store, orig)`. `Refused::Argument { index, arg, bound, unmet }`.
- Inside the crate, for a question that is being asked: `implements::check(cx, v, t, constraint)`, `holds`, `asserts`, `unassertable`, `commonunder::common(cx, typ)`, `predicates::specific(cx, at) -> Option<Cow<TypeSet>>` (the kept set, not a copy), `predicates::set_comparable`, `terms::subset`.
- Not built: the Go 1.20 message of `implements` (needs the checker's Go version), the `cond` callback of `commonUnder`.

Recorder:
- Records `impl`, `sat`, `assert` (two types on top), `core` (one type), `valid` (program ends in `check:N:C`), in `tools/gofixtures/implements.go` with random stream 32. `-gate implements > src/tests/implements.tsv` is the fifth gate file (881,309 bytes, limit 1,000,000; first 220 rounds).
- `iface:M:E` needs the M methods pushed before the E embedded types.
- An answer is `public inner`: the API's answer (`-` where the top has no interface under it) and the checker's with its cause.

Lessons:
- The break tool mutates worker copies. A killed run leaves a mutated file AND a build of it. Restoring files with tar keeps old mtimes, so cargo does not rebuild and every later verdict is wrong: `touch` the sources after refreshing, and run the tests once in a worker to see them pass.
- `BREAK_CHANGED=1` alone also breaks every unchanged tracked file: pass the list of changed files as the third argument.
- One-line breaks cannot remove a whole `if` block. 43 breaks by hand (a test dropped, a branch dropped, arguments swapped; script was `/tmp/manual/run.py`, lost with the container) found 10 more gaps after the tool found none.
- A type set keeps a term with a tilde only for a type that is its own underlying type (`~N` of a defined type takes no type), so "tilde: the type itself, else its underlying type" is one way.
- `specific` copied the terms of a type set for each question: `core/union` read 44 ns against Go's 28, and 28 after handing out the kept set.
- A backticked file name in the crate's `CLAUDE.md` must be a path from that directory (`src/commonunder.rs`).

Next: unification and inference (Go's `unify.go`, `infer.go`; needs `Identical` with a `Context` and the comparer's `ignoreInvalids` mode), then the checker.
