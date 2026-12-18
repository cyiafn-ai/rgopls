---
name: golist test variants (go list -test)
description: Read before changing the -test part of crates/golist or mapping its listing in the server
---

Thread "Build package loading", 2026-12-08. PR 67, merged 2026-12-08 (main e9b35fa). Adds to golist.md and golist-proof.md. The repo's `crates/golist/CLAUDE.md` and `src/CLAUDE.md` hold scope and invariants.

For the server: `Request { tests: true }` is gopls's own call. Per root with test files the listing adds `p [p.test]`, `p_test [p.test]`, `p.test` and recompiled copies; `Package::for_test` is ForTest. The one GoFile of `p.test` is `golist::TESTMAIN` (`<testmain>`): gopls drops a test main whose single file is in GOCACHE, so drop it or map it to a GOCACHE path. New declines: `NeedsGo::GoDebug` also for a `//go:debug` line in a test file, `NeedsGo::TestCopies(path)`.

How Go does it (confirmed by records, Go 1.27):
- After all roots are loaded, per root in order: test imports load under stack label `p (test)`, xtest imports under `p_test`, the test program's deps (`os, reflect, testing, testing/internal/testdeps` + linker deps) under `testmain` with no parent. ptest is a copy when p has TestGoFiles or is `main`, else p itself.
- `loadTestFuncs` parses every test file whole; the first syntax error or wrong signature goes to `p.test` unless it has an error. `isTest` uses `unicode.IsLower` (category Ll).
- `recompileForTest` copies every package between `p.test` and p (and every `main` package other than the test program and ptest), then a BFS from ptest finds "import cycle not allowed in test", which overrides ptest's error even when ptest is p.
- Renaming to `path [p.test]` happens after the build pass, so during the build copies share p's import path.
- The build pass keys what it learns by an action id (import path, dir, files, ForceLibrary, deps). `cacheSrcFiles` runs before the "no Go files" check, so of two test copies of one package without Go files only the first built gets "no non-test Go files", the second is a cache hit without error. Which is first is Go's action order. golist declines (`TestCopies`) whenever two such copies are listed; the recorder's `canonical` applies the same rule.
- With a GOROOT lacking testdeps Go says `cannot find package` with ImportStack `["testmain"]`.

Proof: 182 seeds, 39,999 + 19,999 edited seeds (35,372 with -test), `tools/std.sh` on the real std with tests (2,659 packages), 191 breaks of the new code: 161 compiled, 148 caught, 13 cannot change an answer. Speed with a test file: 38.8 ms against 80.2 ms warm go list on 223 packages, peak 8.7 against 30.5 MB.

Lessons:
- The 40,000-record file found the build-cache case once in 39,999; the 176 seeds and 20,000 records had not. Record the large file after the code is thought finished.
- A seed that is not declined must hold no `//go:debug` line with a valid setting, not even in an ignored file: an edit revives the file, Go answers without a word and the record differs. Use `nosuchsetting=1`.
- A new decline that Go answers needs its rule in the recorder (`canonical` in `tools/gofixtures/main.go`), computable from Go's JSON alone. That forced the coarse rule for `TestCopies`.
- Changing a seed changes the random stream of every edited seed: both large files must be recorded again (12 and 6 minutes).
- Verify each table row against the real `go list -test` before writing "given to go list" in a comment.
- The cgo tool refuses a seed with cgo for another system (android/arm): such cases are edge tests in `src/tests/edges.rs`.
- `git stash -u`, `git merge --ff-only origin/main`, `git stash pop` worked to move uncommitted work onto a moved main; conflicts were only in gounicode.
