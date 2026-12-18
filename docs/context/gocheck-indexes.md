---
name: gocheck slice 8, index and slice expressions
description: Read before the next checker slice (type assertions, built-in calls, functions) or a recording
---

Thread "Build the Go type checker" (continues "Build Go constants and checker types"), 2026-12-10, on Opus 5.5 medium. Slice 8: `x[i]`, `x[i, j]`, `x[i:j:k]`, `T[int]` where a type is read, map index with `, ok`. PR 109 (`feat(gocheck): check index and slice expressions as go/types does`). `crates/gocheck/src/CLAUDE.md` ("Index and slice expressions", "Deep nesting", "Left out") and the crate `CLAUDE.md` (results of 2026-12-10, break tally, benchmark) hold the design. gocheck-literals.md has slice 7.

API changes other crates meet:
- gocheck: index and slice expressions are checked. Still `Unchecked` for type assertions, function literals, type parameters, built-in calls, calls of function values, functions, imports. Any literal, operator, call, composite literal or slice where a type is read is now Go's `X is not a type` (was declined).
- `index::Indexed::of(tree, e)` gives the parts of `x[i]` / `x[i, j]` (x, lbrack, first, rest); use it rather than matching `Built::Index`/`IndexList`.
- `FileInfo` record of an expression that is pending (untyped) is not overwritten by a later typed record (Go writes its untyped map last).
- Hang fixed (was on main): after `Unchecked::Deep`, `inside` in `cycles.rs` stops the `valid_type` walk. The same test in `deep::nested` cost 0.2% of every check, so it sits in the walk.

State that must go on:
- Gate files: `recorded.tsv` about 720,000 bytes (899 packages by hand at two versions), `random.tsv` about 723,000. Limit 1,000,000 each.
- Recorder: `indexed.go` (hand; `indexedPackages` starts with the hang package, Go answers `overflow`), `indexing.go` (random; `g.indexes` = three of four selecting packages). Random packages with an index: 6%, with a slice: 4%.
- 1,308,910 records (seeds 1 to 5) agree; recording seed 5 found the hang.

Go facts found:
- `type T [p[0]]int` parses as a type parameter list: write the length in parentheses in hand packages.
- Go 1.27 `multiExpr` keeps the mode of a map index shared by `v, ok`: the error says `map index expression`.
- `T[int]` with `T` an alias of the invalid type gives `T` itself, no error (Go's `isValid` reads through aliases).
- Go 1.27 panics (stuck) on `type T [(struct{ g T }{}.g[0])]int`: the only way found to index a value of a type still being declared.
- Go 1.27 has no `isValid(Underlying)` check in validType's alias path: adding one broke 80 records.

Lessons:
- The CLAUDE.md rule bans `--no-verify`: never commit WIP that way; back up with tar instead.
- `diff -B` in the compare script; Go's `-run` output has blank lines where Rust's has none.
- A large recording that never finishes in Rust may be a hang that is on main too: check the record against a main worktree first.
- `cargo fmt` can push a function past clippy's 60 lines after clippy passed: run clippy after fmt.
- Scratch tools (lost with the container): `/tmp/s8/{one.sh,shrink.py}` (shrinks a differing record by deleting lines), `/tmp/brk/{gen.py,run.py,big.py,try.py}` (try.py: one break against one package, Go and Rust side by side), `/tmp/s8/stat` (counts answered records with index or slice nodes), `/tmp/cg/{new,main,run.sh}` (callgrind; case names are `check/<name>`).

Next slices: type assertions (small, `assertable_to` is in gotypes), built-in calls, functions and statements, imports, type parameters.
