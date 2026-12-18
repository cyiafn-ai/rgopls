---
name: golist and the go command's read-ahead (preload), late findings
description: Read before touching golist's Download rule, modinfo.rs, the recorder's "or" answers, or Disk
---

Thread "Build package loading", 2026-12-09, found by the last large recordings of the required-modules slice. Adds to golist-modules-design.md.

Go's read-ahead (`preload` in `cmd/go/internal/load/pkg.go`, Go 1.27):
- `PackagesAndErrors` starts a goroutine per matched package (`preloadMatches`), and whoever loads a package's data first (`loadPackageData`, cached per path) preloads its build imports: a goroutine only when the data loaded without error, the listing itself (`loadImport` with `pre`) always, but `load` passes `pre = nil` for the imports of a package, so only packages of the command line and test imports of those get it from the listing. `flush` at the end cancels what has not started.
- `loadPackageData` calls `PackageModuleInfo` for every package with a directory. For a module of the cache that reads `.info`, and without the file asks the proxy. So Go can go to the network for a module that the listing never shows.
- When does the listing stop short of a preloaded package: `(*Package).load` returns before the import loop on a file name collision by case (`a.go` and `A.go`), an unsafe file or directory name, and a few more `setError; return` places. A scan error alone does not stop the imports (x is still listed).
- It is a race. 30 runs each with a missing `.info` (script `/tmp/preload/exp.py <case> <runs>`, cases single, pos1..pos3, nonroot, collide, nonrootcollide, testimport): single root 30 asked, first of three roots 29, second 22, third 17, a non-root package 0.

What golist does: `modinfo::describe_all` describes every module the walk found a package in (`Modules::all_used`), listed or not, so a missing `.info` there is `Download`. More than Go in most runs, never less. Listed in the crate's CLAUDE.md under "The read-ahead of the go command" and "Differences from Go".

Recorder: for an input whose cache has a module directory without its `.info` file and where Go did not ask the proxy, the record holds both answers with a line `or` (`lacksInfo` in main.go), and the test uses `recorded::compare_file_among` (new, shares `is_among` with `compare_among`). Not in `-seeds` mode: a seed has one answer, a racy one says `declined=` (declined seeds are not run through Go). A seed that names a file of `/mc/cache/download` as a directory (`-- /mc/cache/download/example.com/x/@v/v1.0.0.info/ --`) goes without that file.

Other late findings:
- Builder order: a binary-only package returns before the "no Go files" check, so a package with `//go:binary-only-package` in a `package documentation` file plus a test file gets no error from `go list -compiled`, and its importer keeps CompiledGoFiles (`build` in list.rs).
- `Disk::read_dir` failed with NotFound when a file vanished between readdir and stat, and `Tree::kind` asks the parent's listing, so a module in a busy `/tmp` looked absent ("lstat ./: no such file or directory", 1 run in 5 while a recorder worked in /tmp). Now a vanished entry is left out. The mechanism was inferred from the code and pinned by a unit test, the failing run itself was not traced. Open idea, not done: a `Files::kind(path)` so the parent of the module root is not listed at all.
- `/tmp/dupwork/replayq.py <file.tsv> <n>` replays a record with the real go and a logging proxy (`logproxy.py`, port 18474); `/tmp/seedwork/show.py <file>` shows the first differing record as a diff, `/tmp/seedwork/stats.py <files>` counts kinds of records. Rewrite if gone.
- Lesson: a recording that passed once is not proof for a racy rule. Three "final" recordings each found one new thing (1 in 20,000 to 40,000), so record again after every fix until a run is clean.
