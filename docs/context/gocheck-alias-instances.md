---
name: gocheck slice 14a-2b, instances of generic aliases
description: Read before slice 14b (generic functions) or when changing the recorder's decline rules
---

Thread "Build the Go type checker", 2026-12-13, Fable 5.2 high. PR 143 (`feat(gocheck): check instances of generic aliases as go/types does`). After it only `import "C"`, functions with type parameters and receivers with type arguments are declined (all by syntax, `built.rs`). Design: `crates/gocheck/src/CLAUDE.md` (bullet "An instance of a generic alias is made at once"); proof and breaks: `crates/gocheck/CLAUDE.md` ("### Instances of aliases").

What it took: small. `gotypes` already made alias instances (`new_alias`, proven by its own gate files). In `gocheck/src/instances.rs`: for an alias with the wrong count, `gotypes::hashes` first (Go writes the instance hash before it counts; it panics on an incomplete alias, so stuck), then the count error at the index expression and the invalid type; otherwise `instance` and the same delayed `check_instance` (`origin` gives the generic type of either kind). The test helper `tests/made.rs` shows what is under an alias instance through `unalias`.

Go facts:
- Go's `instance` for an alias: hash, lookup, then `validateTArgLen` at once (not delayed), then `newAliasInstance` substitutes into `fromRHS`.
- `type T[P any, Q T[int]] = P` panics in the hash ("incomplete alias"), also a type argument that is an unread alias (`type A[P, Q any] = int; type U T; type T = []V; type V []A[T]`) before the count.
- A receiver that is an alias instance (`func (A[int]) m()`) is a receiver with type arguments: still declined by syntax until 14d.

Recorder rule tightened: `mayDecline` is now only a struct tag that is no UTF-8. Before, any package with a generic type and an index expression allowed `unbuilt` beside panic, overflow or silent (3,522 of 1.3 M records). When a later slice adds a decline that is found while checking, widen `mayDecline` again for exactly that.

Proof: 1,314,735 records seeds 1-5 agree from the first run (66,487 unbuilt, was 74,380); gate 2,959 hand records (1,478 packages + 3 versioned; recorded.tsv 1,200, recorded2.tsv 800, recorded3.tsv 959) and 1,200 random; 22 breaks by hand, 20 fail, 2 harmless on 300k (origin of an alias instance; hash of an alias instance written with the generic's right-hand side). Callgrind old cases -0.07..+0.03%. `check/aliases` 1.38 ms vs 10.4 ms.

Lessons:
- Recording 1.3 M records takes about 75 minutes on this machine (one process, sequential files); start it first and work beside it. Record with a copy of the recorder binary (`rec28c`) so that rebuilding the recorder for new hand packages does not disturb the run.
- The gate's duplicate check fires on two bench generators with one shape: write one function with a flag from the start (`examples/bench/generics.rs`, `table`).
- `tests/words.rs` lists what is declined by syntax and what is checked: move cases when a decline goes away.
- A by-hand break runner is enough for a small slice: /tmp/brk28/run.py (list of file, old, new; applies, runs `cargo test -p gocheck -p gotypes --lib` with a kill after 420 s, restores in `finally`).
- The callgrind main worktree is /tmp/s8/main (detached; move it to the merged main before each slice), crates /tmp/cg/main and /tmp/cg/new, `mk.py` makes their main.rs from the bench.

Next: 14b generic function declarations and bodies with operands of type-parameter type, 14c generic calls with inference, 14d generic receivers (Go 1.27 also has generic methods), then `IgnoreFuncBodies` for the server.
