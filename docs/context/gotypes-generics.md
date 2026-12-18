---
name: gotypes instances and substitution
description: Read before using instantiate, expand or settled of gotypes, or building generics part 2 on them
---

Thread "Build Go constants and checker types", 2026-12-09. PR 69 on `crates/gotypes` (generics part 1, merged, main 768ab9b; the lead thread was told). The crate's `CLAUDE.md` (numbers, break tally) and `src/CLAUDE.md` ("Instances", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `instantiate(&mut store, ctxt: Option<CtxId>, orig, &targs) -> Option<TypeId>` (no validation), `new_context`, `instance_of(store, typ) -> Option<Instance>`, `type_params(store, typ)`, `expand(&mut store, typ) -> Option<TypeId>`, `settled(&mut store, |store| question)`.
- Any question asked of a store with instances goes through `settled`, or check `store.instances.pending()` after it: a question under `&Store` only notes the instance it needed (`Instances::want`) and answers without it.
- Inside the crate: `instantiate::instance(store, (orig, targs), expanding, ctxt)` is Go's `Checker.instance`, `Subst::new(store, (tparams, targs), expanding, ctxt)` then `.typ(t)` and `.broken()`, `typehash::instance_hash(cx, orig, targs)`.
- Not built: methods of instances, lookup and method sets through instances (`Walk::enter` still tells defined types apart by number), validation, `implements`, unification.

Recorder:
- Record `inst` and words `keep:K`, `load:K`, `inst:N:C` are in `tools/gofixtures/generics.go`, with their own random stream. `-gate generics > src/tests/generics.tsv` is the third gate file (first 960 of 1,500 random programs, to stay under 1,000,000 bytes; it is at 945,179).
- `keep` leaves its item on the stack. Seven handwritten pairs had an extra `load` after `keep`, so `same` compared a type parameter with a function type and proved nothing. A break that survived showed it. Read Go's answer (`-run "same <program>"`) for every new handwritten program.
- `GOFIXTURES_WHY=1` with `-run` prints what Go panicked for.
- The recorder skips a `same` or `inst` where Go panics comparing generic function types inside its substitution (`comparedGeneric` looks at the stack).

Lessons:
- New match arms in `Compare::open`/`under` and a bigger `type_steps` cost every old size, lookup and text case 16 to 61 instructions. Fixes: return early for the common case, `#[cold]` for the unexpanded instance, `#[inline(never)]` for the rare tail (text in brackets). Measure old cases against a build of main with callgrind (`/tmp/cg2`, `/tmp/cg2b` scratch crates, lost with the container), because times on this machine swing by 10 in 100 with code layout alone.
- A kept type set that is broken must fail the question again when it is read: the second pass of `settled` reads the kept set. Only a program with a broken interface beside an unexpanded instance in one union shows it.
- The break tool takes `BREAK_CHANGED=1` to break only lines that differ from HEAD. Worker copies must be refreshed with tar (no rsync).

Next, part 2: methods of instances (Go's `Named.Method`, `expandMethod`), lookup and method sets through instances, `Walk::enter` by identity. Then `implements`/`Satisfies`/`AssertableTo`/core types and validation in `instantiate`, unification and inference, then the checker.
