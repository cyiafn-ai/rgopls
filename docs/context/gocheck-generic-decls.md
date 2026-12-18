---
name: gocheck slice 14a-1, declarations of generic types
description: Read before slice 14a-2 (instances) or any later generics slice; Go facts, the decline rule, traps
---

Thread "Build the Go type checker", 2026-12-12, Fable 5.2 high. Slice 14a-1: generic type declarations (type parameter lists, constraints, scopes); nothing is instantiated. Design: `crates/gocheck/src/CLAUDE.md` ("Type parameters", "Package unsafe"); proof, bench, breaks: crate `CLAUDE.md`.

Decline rule (same in `built.rs`/checker and recorder `built.go`): syntax: a generic TypeSpec with an array length (not a bare identifier) that names one of its type parameters. While checking: where Go sets out to make an instance (`check.instance`): recorder sees `Info.Instances` not empty, or an error `not enough/too many type arguments for type` (alias count), or a panic with generic spec + index expression (`mayDecline`). Safety net: `Checker::finish` declines on `store.instances.take_stray()` (a question that needed `Need::Bound` outside `gotypes::settled`).

Go facts:
- A `//go:build` line never gives a file a version below go1.21 (`versionMax(fileVersion, go1_21)`). Hand packages are recorded at "" and go1.12: an old file must have NO build line.
- Type sets are computed at `check.version` of the file that asks first, not of the file that wrote the interface: an interface with `comparable` in a go1.21 file converted in a go1.12 file is computed "early".
- Go's instance hash writes the alias and type arguments in hash mode, and writing an interface for a hash computes its type set (errors earlier, embedded defined types get their underlying type). 14a-2 must do what the hash does; the alias count error moves to 14a-2.
- `use` (`use1`) calls `rawExpr(..., allowGeneric=true)`: no "without instantiation" among arguments only marked used.
- typeDecl: `versionErr` suppresses the later `using type constraint` check. The parser never gives an empty type parameter list.
- `tParamList` groups neighbours by pointer identity of the bound: `[P, Q any]`, `[P C, Q C]` group; two written `interface{}` do not (the checker makes a fresh empty interface for a written constraint).
- A defined type found to hold itself (validType) gets rhs Invalid, but if something asked its underlying type before (an array length with a literal of a struct that embeds it), the struct stays under it: `hasVarSize` walks rhs and says constant, then `Sizeof`/`Alignof`/`Offsetsof` recurse until Go's stack overflows. `Sizeof` of `[0]B` is 0 without recursion, `Alignof` recurses. Rust: `Store::recursive` + `gotypes::is_endless`/`is_empty_array`, declined as Deep. main had a real stack overflow here before this slice.
- `comparable` beside a struct with a field of type-parameter type asks under(P) inside a type set: `Delayed::TypeSet` runs in `settled`.

Older differences fixed in the same PR: subscript digits U+2080..2089 stripped from messages; `using type constraint q.C requires go1.18`; `embedding constraint interface q.C requires go1.18`.

Traps:
- LLVM does not inline a callee with large stack use into a recursive caller; a second call site loses the single-caller bonus. The syntax walk in `built.rs` is one non-recursive loop for that reason. Inlining flips move instruction counts by ±0.5%.
- `Declares::Type { spec, alias }` keeps `Decl` at 56 bytes.
- Never edit Rust sources while a background `cargo test` loop over the record files runs: it rebuilds between files.
- After `git stash pop` onto a new main, rebuild the recorder and callgrind crates.

Proof: 1,312,690 records seeds 1-5; hand gate 1,288 packages in three files (recorded.tsv 1,200 records, recorded2.tsv 800, recorded3.tsv rest), random gate 3 x 400. Breaks: 409 + 74 + 24, 10 harmless survivors.

Scratch (lost with container): recorder /tmp/gocheck-rec26, /tmp/s26 (q.sh, one.sh, cmp.sh, cmpall.sh, ddmin26.py prints the minimum to dd.log, ddcrash.py, bisect.py, count.py), breaks /tmp/brk (gen26.py, run26.py, run26c.py, big26.py <worker> <file|-> <names>), callgrind /tmp/cg (all26.sh, bysym.py).
