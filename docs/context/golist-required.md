---
name: golist with required modules (PR 73): API, declines, late findings
description: Read before wiring golist into the server or changing its test copies, cycles or parser errors
---

Thread "Build package loading", 2026-12-09. PR 73 `feat(golist): list the packages of required modules from the module cache` (merged 2026-12-09, main 9412144). Adds to golist.md (API before this PR), golist-modules-design.md (Go's order) and golist-readahead.md (the `.info` race).

API after PR 73: `Request` gains `module_cache` (GOMODCACHE). `Listing` gains `required: Vec<Required>`. `Package::module: Owner` replaces `in_main_module`. New exports `Root`, `Release`, `Required`, `Owner`. `NeedsGo` gains `Stops` (the go command stops after reading go.mod: untidy, checksum mismatch, malformed go.sum, fatal graph error, dependency too new), `Unpruned` (main module before go 1.17), `Requirement`, `ModuleCache`, `DependencyGoMod`, `Download`, `Sums`, `InModuleCache`, `TestCycle`. Also new: `recorded::compare_file_among`, `gobuild::SyntaxError::sort_key`, public `gomodfile::path_major`, `crates/golist/tools/module.sh <dir>` (golist against go list on a real module).

Answers: a main module with go >= 1.17 and `require` lines whose modules are in the module cache with `.mod`, `.info`, `.ziphash` and go.sum lines. A directory of the module cache as a pattern is answered too (`modules::path_in_cache`, Go's `pathInModuleCache`): gopls asks that way for a dependency's file. Declines with a reason: `replace`, `exclude`, `retract`, `tool`, `godebug`, go.work, vendor, a main module that itself lies in the module cache (`InModuleCache`), a dependency go.mod the strict parser refuses, non-local `...` patterns with requirements.

Proof: 236 seeds, 59,995 edited records (411 with two answers), real modules of 181 to 286 packages, std with tests 2,659 packages. Speed: 44.3 ms against 68.9 ms for a warm go list on 181 packages with 27 from the cache, peak 6.8 MB against 28.9 MB.

Late findings 4 to 7 (1 to 3 are in golist-readahead.md), Go 1.27:
- `recompileForTest` swaps imports to test copies in one pass in order. A package that imports itself maps to its own copy only when the self-import comes after the import that caused the split (`swap` in recompile.rs).
- The build pass (`CompileAction`) gives a package whose error is an import cycle no dependencies, so "no non-test Go files" is never reported below it (`built` in list.rs).
- `TestPackagesAndErrors` runs each test set in a goroutine. When a package without internal test files gets "import cycle not allowed in test" while another test set copies it, the copy has the error or not (21 against 19 of 40 runs, module `/tmp/cyc`). golist declines with `TestCycle`.
- Parser errors of a test file are a `scanner.ErrorList` sorted by file name, line, column, message, and Go shows the first. A `//line` directive's file name (cleaned, joined with the file's directory) can sort before the file's own name. `TestFault::Syntax` keeps all errors, `variants.rs` takes the least by `sort_key`.

Lessons:
- Adding a seed changes the random stream and makes the seed a mutation base, so each fix opens new shapes. Every 60,000 records found one or two rare differences in packages that do not build. Expect more.
- Peak memory of a short child: poll `/proc/<pid>/status` VmHWM. `ru_maxrss` from a Python parent has a floor near 13 MB.
- All golist recorders share `/tmp/rgopls-golist`, and `seeds.txt` is embedded per `go run`: never two recordings at once, no seed edits while one is pending.

Next slices, not started (order mine, not confirmed): `replace` (marker tests use local replaces), main modules before go 1.17, `ParseLax` in gomodfile, non-local `...` over the build list, go.work, vendor, `pathInModuleCache`, a disk reader that reads a prefix, a cache of scanned directories agreed with the lead.
