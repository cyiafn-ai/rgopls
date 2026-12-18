---
name: rgopls package graph (C1, C2a)
description: Read before wiring metadata::build, Graph and workspace_packages into the server, or touching filters or the graphs recorder
---

Lead thread. C1 = PR 88 (merged): `crates/rgopls/src/metadata` (`build(loaded, scope) -> Built`, `Graph::with/without`, `break_rings`) and `crates/rgopls/src/filters` (`Filters`, `Folder::leaves_out`). C2a = PR 90 (branch `claude/graph-in-server-179682771823570`; merge state in port-progress.md): `metadata::workspace_packages(graph, &Bounds { source, open, filter, by_modules, expand, modules }) -> Vec<(Id, PkgPath)>`, gopls's `computeWorkspacePackagesLocked`. All pure: the server calls none of it yet. What gopls does, Decisions, Differences and Proof are in `src/metadata/CLAUDE.md` and `src/filters/CLAUDE.md`; this note keeps what is not there.

Next is C2b, the graph in the server: plan and gopls facts in rgopls-graph-in-server.md.

gopls facts (v0.24.0):
- `Snapshot.load` only puts packages into the graph whose ID it lacks; `clone` only deletes (`Update` with nil). So `Graph.Update` never replaces in gopls's own flows.
- go/packages drops an import of the package itself and the import that closes a ring within one load, in the order of a Go map: with two ways into the ring the load has several answers, one maybe once in eight loads. `load::list` walks imports in path order (a documented Difference). gopls records an import of a package without a name as missing (`""`).
- It gives every package with Go files some compiled files (the fallback runs after the cgo and non-Go-file workarounds), but `unsafe`.
- The made-up package of a query `dir/...` keeps that path only when `go list -m -json all` lists no module whose Dir holds it. Otherwise go/packages renames it `<module>/...` and gopls's module-error branch is not reached. Seeds for module errors need `l.all` set to a module elsewhere (`unloadable` in `graphseeds.go`).
- `moduleErrorMap.Error()`: `%d modules have errors:\n` then `\t<path>:<first Msg>\n` sorted; the last package of a module with errors counts.
- A file package (`command-line-arguments`) whose renamed ID equals the ID of a package it imports: gopls takes it for a self-import, records no edge and does not build that package.
- `isTestMain`: PkgPath ends `.test`, name `main`, no Go file in Dir.
- Workspace packages: `Graph.ForFile` keeps every real package of a file and drops file packages when a real one exists, so the packages of open files can be read off it, but file packages must be asked file by file.

Recorder: `record.sh graphs`, `record.sh filters`; dump files `graphs.go`, `graphseeds.go` (130 seeds), `graphrandom.go`, `cache/rgopls_metadata.go` (`RgoplsWorkspace(view)` returns the choice for a graph). Record head has 13 fields (9 to 13: view type, narrow, modFiles, files on disk, open files); an `S` line follows every graph. `looped` makes the recorder build a load with an import cycle 60 times (895 of 20,128). 20,000 graphs take 17 minutes alone. While one records, build a second binary (`go build -o $work/dump2`) instead of rebuilding `dump`.

Lessons:
- 20,069 random graphs agreed while no record reached module errors, a ring of two, two rings or a replaced package, and one real difference was in. Break first, then aim the random generator at what the survivors show.
- One differing record in 20,126 was the recorder's fault (one answer of two seen). Read the record before touching the code: fix the recorder so the replay stays all-equal, because the replay shows only the first difference.
- An assert in the replay (`is_sorted_by` on `Found.packages`) catches an order the graph would hide.
- The recorder runs in the directory above the loads, the tests elsewhere: the replay sorts the `F` lines as the recorder saw them (`Stage::home`).
- Break trees: copy `crates/rgopls/src` into the scratch trees again after every source change, and check every `old` text still occurs once. Rewrite the break list after a speed change: 5 of 38 survived first.
- Benchmark with a few files open: a source without open files hid 2,000 hash lookups (38 µs of the plain way).
