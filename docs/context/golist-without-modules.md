---
name: golist without modules (GOPATH mode), PR 76
description: Read before wiring golist into the server for folders without go.mod or changing gopathmode.rs
---

Thread "Build package loading", 2026-12-09. PR 76 `feat(golist): list a folder without go.mod as the go command does`. Adds to golist-required.md and golist-marker-loads.md.

API after PR 76: `Request::modules: ModuleMode` (GO111MODULE on, auto, off) and `Request::gopath`; `Listing::module: Option<Module>` (None without modules). New `NeedsGo`: `InGopath` (a package or directory of GOPATH, or a GOROOT/GOPATH directory as pattern or import), `Versioned`, `GopathEntry`, `Lost`, `ImportComment`, `EndlessBuild`. gobuild: `Scanned::scan_with_comments`, `Package::import_outside_modules`, `importcomment.rs`. Not answered: `...` patterns, packages of GOPATH, Go files as patterns.

What the server must do itself (golist reads no environment): pass GO111MODULE and GOPATH; run the go command when GOWORK or GOFLAGS is set (gopls sets GOWORK=off for some loads, golist stops at go.work); run the go command for a load where a package outside GOROOT has `Compiled::Cgo`, because only the cgo tool knows its errors (one marker load differs for that).

Go 1.27 facts found:
- Without modules a non-local import is read by `BuildContext.Import` (go/build with ImportComment), never through the module index. Only a local import of a GOROOT directory would use the index, and golist declines that.
- No toolchain switch without modules (`toolchain.Select` returns when modules will not be enabled): `GOTOOLCHAIN=go1.27.0 go list` in a folder without go.mod is the machine's Go. Call the 1.27 binary itself.
- Race 1 (`Lost`): the error for an import found nowhere names the vendor directories of the importer under GOROOT that asked first. Linker imports count (arm adds `math`).
- Race 2 (`ImportComment`): one reading per directory, so a comment that refuses one of two written paths gives an error or not by who read first.
- Crash (`EndlessBuild`): `loadImport` replaces a package's import-cycle error with `non-canonical import path`, and `CompileAction` follows imports of every package without `IsImportCycle`: stack overflow. Could be reported upstream (not done, needs the owner's go-ahead since it posts outside the project).
- The build runs SWIG before its no-Go-files check. Fixed a fault from PR 65: a SWIG package with only test files that another package imports now declines `Swig`.
- `Resolve` for test imports of a package not loaded for tests calls `vendoredImportPath` even for a local path (`odd/vendor/./inner`).

Proof: 270 seeds (238 in seeds.tsv, 32 in outside.tsv: split because a test may not include a file over 1 MB; recorder `-seeds seeds|outside`), 59,997 edited records equal (7,940 answered without modules, 630 with two answers). gobuild 2,680 seeds, 750,006 answers. Marker loads: 439 of 471 equal (291 before), 31 declined (21 go.work, 5 Go files, 3 godebug, 1 unpruned, 1 replace), 1 cgo difference. Speed: folder without go.mod, 224 packages, 45.3 ms against 114.6 ms warm go list, 7.4 against 28.8 MB; module mode unchanged (209.1 against 208.8 M instructions).

Lessons:
- Finding the import comment for every file cost module mode 3.4% instructions. Only scan it when asked.
- A recorder that sees a crash has no listing, so its record takes any decline reason as an alternative (`endless` in gopath.go).
- Break rounds (130 breaks) found two real faults that 60,000 records met once or never. Read survivors by rule.
- `git add -N` entries break `git stash` and a later merge. Stage with `git add -A` before stashing.

Next slices by marker loads gained: go.work (21), Go files as patterns (5), godebug and `//go:debug` (3), `replace` (1). Then `...` without modules, GOPATH packages, go < 1.17, lax go.mod parsing, vendor, a cache of scanned directories agreed with the lead.
