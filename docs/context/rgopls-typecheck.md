---
name: rgopls type errors in the server
description: Read before touching crate::typecheck, serve/checking.rs, the typed recorder, analyzers or passing.txt
---

Lead thread, 2026-12-12, PR 134 (merge state in port-progress.md). Rules: `crates/rgopls/src/typecheck/CLAUDE.md`, `serve/CLAUDE.md` ("The types of the packages of a view", "Differences from gopls"). This note keeps what is not there.

Built: `crate::typecheck` (`Typed` per view, one gotypes Store, checks stand by file `Stamp`, package `Arc` and import serials; tests in `typecheck/tests/`), `serve/checking.rs` (PackageDiagnostics, `UNCHECKED`, `UNTIDIED`), `serve/overlay.rs`, `Diagnostic` with code, tags, relatedInformation, `golang::File::displaced`, gocheck `Config.name`.

gopls facts (v0.24.0):
- The full diagnosis runs about 50 analyzers; none are built. `CombineDiagnostics` merges an analyzer diagnostic with the same range and message into the type error and replaces its tags, so `declared and not used` loses tag 1 where `unusedvariable`'s fix is not deletion-only (`x := f()`). Others add diagnostics (`unreachable`, `unusedfunc`, `structtag`). The four that go by type errors (unusedvariable, fillreturns, nonewvars, noresultvalues) are the next slice.
- Publishing sorts by (range, source, message) unstably after a map walk: ties come in either order.
- A syntax error below a `//line other.go:N` comment: gopls looks the error up in the named file and logs `unable to compute positions for parse errors`. rgopls declines the package (UNCHECKED).
- A workspace package whose file is not on disk: gopls logs `warning: diagnostics failed: stat ...`; rgopls says UNCHECKED.
- gopls runs `go mod tidy -modfile=<temp>` after every diagnosis; a stand-in go must exit 0 there or gopls logs `tidy: diagnosing ...`.
- `Checked.stuck` is where go/types panics, so gopls dies. rgopls declines that package, starts a new store and walks once more.

Still UNCHECKED: `import "C"`, type parameters (gocheck slice 14) and anything importing such a package, so real projects (generic std code) stay unchecked until slice 14. Also packages with go list errors or DepsErrors, and the package made for a file without one.

Proof (quiet machine): 23 seeds equal; 5,020 random sessions: 4,702 equal, 152 analyzers, 157 the line-directive notice, 9 tie order. Recording while cargo ran made gopls differ from itself in 28 sessions: never build during a recording. Breaks: 65 of 79 caught; the 14 others are speed only or gopls branches gocheck's output never reaches.
Speed (keystroke to diagnostics, median of 100): 100 functions 0.22 ms against 1.38; 2,000 functions 3.3 against 13.3; 20 files x 100 functions 3.8 against 10.1 (every file is parsed again per check: caching parsed files is the next gain); peak 19 MB against 160 MB with `SPARE` 8 (64 gave 51 MB).
Marker tests: 15 pass (4 on main before): diagnostics/initcycle, issue59005, issue60544, issue60605, issue69505, issue71812, issue81590, parseerr, rundespiteerrors, strangefiles, fixedbugs/issue61543, foldingrange/parse_errors, format/noparse, modfile/godebug_bad, workfile/godebug_bad. `passing.txt` is still empty: a listed test needs go1.27 first in PATH in the gate and CI has go1.24. Asked the owner on a card 2026-12-12; do not add a toolchain download without the answer.

Gate lessons: the context check does not resolve `..` in a `.rs` path (write `serve::checking`); a new file must be `git add`ed before `cargo xtask guard` sees it; clippy's type-complexity limit is low (name tuple and nested generic types); an inherent method may not share a name with a trait method (`Texts::read`); server tests that wait a fixed 300 ms for a diagnosis fail under load: use `unbuilt::listen_for`.

Scratch (in /tmp/tc, lost with the container): `cmp.py`, `classify2.py FILE.tsv`, `bench.py`, `breaks2.py`. The replay test `dumped.rs` (`RGOPLS_DUMP=FILE`, writes FILE.got) was not committed.
verify-rgopls: `features/type-errors.md`, sessions `typed.jsonl` and `typed-disk.jsonl`; the reference gopls can be a link from `$HOME/ref/bin/gopls` to `/tmp/rgopls-record/gopls`.
