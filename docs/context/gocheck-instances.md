---
name: gocheck slice 14a-2a, instances of generic types
description: Read before slice 14a-2b (alias instances) or any later generics slice; Go facts, design, traps
---

Thread "Build the Go type checker", 2026-12-13, Fable 5.2 high. PR 139 (`feat(gocheck): check instances of generic types as go/types does`). Instances of generic defined types in type expressions are checked. Still declined: instances of generic aliases (14a-2b), generic functions (14b, 14c), generic receivers (14d). Design: `crates/gocheck/src/CLAUDE.md` ("Instances"), `crates/gotypes/src/CLAUDE.md` (`settled`, held sets); proof, bench, breaks: `crates/gocheck/CLAUDE.md` ("### Instances").

Design that held:
- No eager expansion. Every checker question goes through `gotypes::settled` (`gocheck/src/ask.rs`): ask once, loop only if an instance was needed. A need noted outside `settled` is a stray and declines (`Checker::finish`).
- A question keeps the FIRST thing it needed, not the last (declaration order of two embedded instances' methods).
- Methods of an instance are made on demand, also before the method's declaration is read (Go's `expandMethod` reads the declaration first). A method asked for while its own signature is read: Go panics, so stuck.
- Deep vs stuck: expansions that each made the next (`each_made_the_next`) are stuck (Go runs longer than the recorder waits); ones that go into type arguments are Deep. Once stuck, a Deep decline is dropped.
- Type sets asked for inside another computation are held until the outermost is whole (`Watch::leave`).
- `valid_type` keeps Go's `nest` and `path` in `Checker::walk`; it starts at the declared name with aliases followed.

Go facts:
- `(V)[int, int]` is no panic: `cannot use generic type V without instantiation` comes first.
- `validType` ends at the first type that holds itself, so `type U struct{ b B; U }` behind a ring of B is not reported unless an alias of U or of an instance (`type V = G[int]`) has it walked again.
- A `//go:build` line never goes below go1.21: go1.18 to go1.20 behaviour needs a package version (`versionedPackages` in the recorder).
- Embedded interfaces with one method name and identical signatures are no error; they must differ for `duplicate method`.
- A type argument that is an alias on the way to its own declaration (`type U T; type T = []V; type V []A[T]`) makes Go panic ("incomplete alias").
- Go deadlocks on its own lock where a let-go instance is unpacked and a new interface asks what is under it (`all goroutines are asleep`; `survive.go` knows it).
- `type T[P any] T[map[uint8]P]` asked for its underlying type early: Go goes from instance to larger instance without end; `resolved` stops at the second instance of one generic type with the same right-hand side.

Speed: first count was up to +3.1%; `late::under` inline with the kept cell first, `under_of_plain` inline. Final -1.75% to +1.29% on 25 old cases. `check/instances` 1.62 ms vs 11.8 ms.

Proof: 1,313,810 records seeds 1-5; gate 2,845 records in recorded.tsv (1,200), recorded2.tsv (800), recorded3.tsv (845): 1,421 hand packages + 3 versioned. Breaks: 615 (+88 reworded): 350 fail, 162 no compile; 16 caught only by 300k are hand packages now; 80 pass on 300k too.

Break-round lessons:
- `timeout` on `cargo test` leaves the test binary running: use a watchdog that kills the binary. A break in `expand.rs` can take all memory: `prlimit --as`.
- `pgrep -f name` in a wait loop matches itself.
- Never copy a worker dir while a break is applied.
- The round found one real bug by hand packages written for survivors (alias of an instance in `valid_type`): writing packages for each survivor is worth it.
- After rebasing onto a new main the briefing check found bare file names (`mono.rs`) in prose: write `src/mono.rs`.
- gopls flake: on a busy machine `lsp-same` on `typed.jsonl` can print `different` (gopls leaves out the versionless diagnostics); rerun.

Scratch (lost with container): recorder /tmp/gocheck-rec27, /tmp/s27 (q.sh, one.sh, cmpall.sh), breaks /tmp/brk (gen27.py, run27.py, big27.py, main27.py, ddbrk.py), callgrind /tmp/cg (all27.sh).
