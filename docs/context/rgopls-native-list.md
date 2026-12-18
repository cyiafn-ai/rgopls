---
name: rgopls loads through golist
description: Read before touching load/native.rs, View::native, or loads with unsaved texts
---

Lead thread, PRs 116 and 117 (merge state in port-progress.md). Rules are in `crates/rgopls/src/load/CLAUDE.md` ("Listing without the go command"); this note keeps what is not there.

Built: `load::Native` (`probe` once per view in `serve/loading.rs`, kept in `View::native: OnceLock`), `Native::list`, and (PR 117) `Overlay`, a `golist::Files` with the load's unsaved Go texts (Go's fsys rules). Still to the go command: build flags, unsaved non-.go texts (go.mod has its own overlay rules), texts in GOROOT/module cache or in a directory not on disk.

Facts found while wiring:
- Go's JSON escapes `<` and `>`: TESTMAIN appears as `"\u003ctestmain\u003e"` in `Listing::json()`, so replace the `json::write_str` forms.
- In a broken go.mod go/packages fails on the sizes query (module mode), not on the listing. Sizes are native only after golist answered.
- cgo packages inside GOROOT are fine; only cgo outside GOROOT declines.
- An overlaid file's directory is fresh (the overlay's own file was just written), so Go reads it with go/build, not the index. Visible difference: "use of cgo in test <full path>" (go/build) vs "<name>" (index). The gate test sets on-disk mtimes an hour back (`File::set_modified`) so freshness comes from the overlay only.
- With a warm build cache, go list fills CompiledGoFiles of a package with an error; golist does not (documented in golist's CLAUDE.md). go/packages turns empty CompiledGoFiles into GoFiles, so the load is equal; raw JSON comparisons must apply that rule.
- Stand-in go commands in tests are never probed. In a made-up go script, test `env*` before `*GOARCH*` (the env args name GOARCH).

Scratch levers (in /tmp, lost with the container): /tmp/ab/ab.py compares whole LSP sessions of two binaries (LSP_PAUSE=2); /tmp/ovl is a cargo crate depending on rgopls by path: `ovl <cases> <dirs>` compares random overlays against `go list -overlay` with gopls's arguments, `bench <dir> <file>` times loads with one unsaved file. Rebuild them from this description if needed.

Numbers: first load gopls module 212 ms against 389; load with one unsaved file 181 against 326 (small module 42 against 67).

Marker runner: 4 pass on both main and this branch (strangefiles, issue61543, modfile/godebug_bad, workfile/godebug_bad) but are not in passing.txt. Worth a look.
