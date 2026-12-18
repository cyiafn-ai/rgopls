---
name: package loading (gobuild, golist)
description: Read before working on gobuild, the native go list replacement, or wiring loading into rgopls
---

Thread "Build package loading", started 2026-12-08. Goal: natively what gopls gets from `go list` (go/packages runs `go list -e -json=<fields> -compiled=true -test=true -export=false -deps=true -find=false -pgo=off`; gopls's first load of a folder is `./... builtin` or `./ builtin`). Proof target: equal to `go list -json -deps` on GOROOT and on the marker test modules. `crates/gobuild/CLAUDE.md` has the commands, numbers and differences from Go. How it was recorded, broken and profiled is in package-loading-lessons.md.

Plan, four PRs (order confirmed by the lead thread 2026-12-08 18:10 UTC):
1. PR 48 (merged): `Context::match_file` = Go's MatchFile.
2. PR 52 (merged, main b425f4b): `Scanned::scan(name, read)` reads a file once, whatever the build; `Package::import(context, Flavour, dir, &scanned)` = Go's ImportDir with `files: Vec<Listed>`, `declarations` (imports and embed patterns, each with a file index and a `Place`; `Package::position` makes Go's position on demand) and `fault`. `Flavour::Build` is go/build, `Flavour::Index` the go command's module index (GOROOT, the module cache and any directory whose files are older than 2 seconds; gopls overlays are fresh files, so those go through go/build). They differ only on broken packages (list in `crates/gobuild/src/CLAUDE.md`). Also crate `gopath` (Go's Clean, Join).
3. PR 65 (merged, main 8621a2e) is `crates/golist` for `-test=false` (notes in golist.md, golist-proof.md); PR 67 (merged, main e9b35fa) adds the `-test` variants (golist-tests.md). Scope: the package graph for one main module with no requirements plus the standard library, with the go list fields gopls asks for (Name, ImportPath, Error, Dir, the file lists, CompiledGoFiles, DepOnly, Imports, ImportMap, TestImports, XTestImports, ForTest, DepsErrors, Module, EmbedFiles). `(*Package).load` in `cmd/go/internal/load/pkg.go` adds implicit imports (cgo: unsafe, runtime/cgo, syscall; main: the linker's deps), resolves embeds, clears CFiles when cgo is off. `-test` adds `p [p.test]`, `p_test [p.test]`, `p.test` and recompiled deps.
4. Then required modules: build list (go.mod, go.work, vendor/modules.txt, module cache `cache/download/<path>/@v/<v>.mod`, dirs `<path>@<v>` with `!`-escapes, MVS with pruning, replace), and a disk reader that reads a prefix (Go reads 4 KiB at a time and stops after the imports; whole-file reads are half of `disk/src`), so `Scanned::scan` needs a way to take a prefix and ask for more.

Shape the lead asked for (slice 5b of the server): one call that takes the toolchain facts, a folder, patterns and a file reader (the server offers `Session::text(uri)` for overlays) and returns the packages with those fields, or an explicit "needs the go command" result. Cgo: gopls uses go/packages TypecheckCgo, where CompiledGoFiles is the one `_cgo_gotypes.go` from GOCACHE followed by raw GoFiles and CgoFiles. So return raw GoFiles and CgoFiles natively and mark the package "needs the go command for the cgo types file", not the whole load. Number to beat: `go list` takes about 1 s for 220 packages (three-file module importing net/http, measured here).

Numbers (2026-12-08, Go 1.27 source tree, 1,369 directories, 8,889 files): from memory 51 ms against 116 ms for go/build, from disk 107 against 161 ms, judging scanned files again 5 ms.

Design decisions (mine, sent to the lead, not confirmed by the owner):
- Native where exact, and an explicit "cannot do this natively" result otherwise (module not in the cache, `exclude`, GOPATH mode), so the server can fall back to the real `go list`.
- Toolchain facts (GOROOT, GOMODCACHE, GOFLAGS, default GOEXPERIMENT tool tags, release) are an input struct; the default experiments differ per release, so they come from one `go` run per view or a table.
- File contents come from the caller, so editor overlays work. Scan once per file and cache it; judge per build.
- The marker sandbox sets GOTOOLCHAIN=local, GOPROXY=file://..., an empty GOPATH; a test's modules are not in the module cache until the go command downloads them.
