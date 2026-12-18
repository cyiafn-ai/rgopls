---
name: rgopls object paths and references
description: Read before touching golang::objectpath, textDocument/references, rename or implementation
---

Lead thread, 2026-12-13. PR 138 (merged, main 31e1e8c): `golang::objectpath::of` = x/tools `objectpath.For`. Rules and break account: `crates/rgopls/src/golang/objectpath/CLAUDE.md`. Not called by a request yet.

Object paths:
- Proof: 301 of 315 seed records and 28,772 of 30,314 random records equal Go, the rest declined by gocheck (type parameters), none by `Unbuilt` (methods of instances). 55 breaks: 35 caught, 2 removed dead code, 1 no-op, 17 change no answer.
- Recorder: `record.sh objectpath` (`dump/objectpath.go`, seeds in `objectpathseeds.go`); 30,000 records take 17 s and 243 MB.
- `recorded::compare_file_partial(variable, answer, least, share)` is the one way to compare an environment file where the code declines inputs; two tests with the same body are a gate duplicate.
- Gate duplicate traps met: an exhaustive list of `Type::` variants in an empty match arm (use `if let`), a test importer shaped like the one in `gocheck/examples/bench/imports.rs`.

References (PR B, in work on 2026-12-13, branch `claude/project-thread-gv7bvi`):
- Scope: package names and every object but methods. Declined by name: methods (methodsets fingerprints and `correspond` not ported), package-level targets where a package in scope has assembly files, template, go.mod and assembly files, a file whose package clause does not parse. UNCHECKED where a package in scope is not checked.
- gopls facts (v0.24.0): `references` picks `packageReferences` when the selection is inside the package name of a header parse, else `ordinaryReferences`; an empty answer is `[]`, other file kinds answer `null`. Local search goes by (declaring URI, offset) in every variant of the declaring file but intermediate test variants; global search by (package path, object path) in workspace packages among reverse dependencies (direct for package-level objects, transitive otherwise), only for exported objects with a path, over identifiers with exported names that use an object of another package. Sorted declarations first, then by URI and range; adjacent equal locations dropped.
- Design: matching across packages by strings, never by ObjId, because each check and each test variant has its own objects. Inspect packages dependencies first: `Typed::inspect` checks a closed package again and gives it a new serial. A file that does not hold the name as bytes cannot hold a reference, so its package need not be checked for the global search.
- Recorder: `dump/referenced.go` (folders `refs` and `far`, group `referenced`, `record.sh referenced`); `dump -files DIR` writes the folder's files for the tests to `src/serve/tests/folders`, so the Rust side includes them and no text is kept twice.
- Instances of generic types (checked since PR 139): Go's objectpath gives a field or method of an instance no path (the walk stops at a defined type), so `of` answers None there, and gopls finds a field of a generic type through instances only in the declaring package (`containsOrigin`); its xrefs index maps only methods to their origin. `Unbuilt` is left for methods of an instance reached through an alias and interfaces without a type set. gopls's `objectpath.For` error means "no global search", never an error to the user.
- Break 77 lesson: a test file whose package has no package under test (`lib_test`) makes gopls skip `awaitLoaded`; only a random session showed it, now a seed.
- Final proof numbers: 22 seed sessions, 139 breaks: 112 caught, 26 harmless, 1 no compile.
- Proof (2026-12-13, before the last seeds): 21 seed sessions (`referenced.tsv`, `swept.tsv`, `sweptlib.tsv`; one file must stay under 1 MB, hence two sweep groups) and all 5,010 random records equal gopls. 139 breaks: 109 caught, 29 harmless, 1 no compile; account in `golang/references/CLAUDE.md`. 32 marker tests pass (new: references/crosspackage, intrapackage, issue60369, issue76872, shadow, typeswitch).
- Speed: see rgopls-parse-cache.md (PR 142). The old "3.98 ms vs gopls 1.35 after a library change" was a benchmark artifact.
- Recorder lessons: the stand-in go lists the same packages whatever the files say, so a changed import never changes the graph. Sessions run with `diagnosticsDelay` 1h; an open or a change loads the file's own package at once, so packages are stale at a request only after a close (`shut`). gopls awaits stale packages only for an exported object with a path and for a package ask with a narrowest package; an unexported field of an exported type has a path and is the seed that tells the two apart. objectpath gives no path to an unexported package-level non-type.
- A package rgopls does not check cannot be listed in a recorded seed (rgopls logs the unchecked type-1 message after the load): `refs/gen` is on disk, unlisted, and a Rust-only test swaps it into the listing.
- A listed `SFiles` entry counts as assembly only if it ends in `.s` (and must exist).
- `lookup::place_built` is the shared start of a place request that refuses assembly and template files (highlight, definition, references).
- Break tool: `/tmp/brk/rf.py` (lost with the container); stage 2 replays 2,000 random sessions per survivor at about 2 minutes each.

Marker census after PR 137: tests failing for one reason only: Completion 73, CodeAction 56, Hover 35, References 14, Rename 14, SemanticTokensRange 9, Implementation 7; 101 tests wait for gocheck slice 14.
