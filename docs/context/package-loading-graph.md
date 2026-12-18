---
name: package loading, the go list graph (PR 3)
description: Read before building or changing the native go list: how the go command loads, what is recorded how
---

Thread "Build package loading", 2026-12-08. Adds to package-loading.md. Go sources: `cmd/go/internal/{list,load,modload,search,imports,modindex}` of Go 1.27.

How `go list` loads in module mode, two walks:
1. `modload.LoadPackages`: patterns to roots (`./...` and other local patterns go through `search.MatchDirs` and `resolveLocalPackage`; `m/...` through `matchPackages`, which also walks GOROOT/src; a literal is itself), then a graph over `scanDir` imports (`imports.ScanDir` or the index `ScanDir`), with test imports of roots because gopls passes `-test`. Each package gets dir, module, err from `importFromModules`. Imports from std resolve through `GOROOT/src/vendor` (`stdVendor`). `scanDir` drops `C` and `appengine*`.
2. `load.PackagesAndErrors`: for each root `loadImport`, which asks `modload.Lookup` for (dir, path, err), reads the directory with the index or `ImportDir`, and `(*Package).load` walks `bp.Imports` again. A path the first walk did not load resolves only if it is in GOROOT, else `errMissing`. So both walks are needed to agree with go list on broken code.
Then `list.go`: `-test` variants, `-deps` post-order (`PackageList`), DepOnly, ImportMap, DepsErrors, JSON by `json.MarshalIndent(p, "", "\t")`. Error `Pos` is relative to the working directory.

PR 56 (first piece): `gobuild::DirImports::scan(context, flavour, dir, &scanned)` = ScanDir in both flavours, `Context::loader_tag` (imports.matchTag: `-tags=android` makes `linux` hold, no `boringcrypto` alias), `GoFile::raw` (the reader's strings where they differ from the parser's imports), `Scanned::irregular` (a link to nothing: go/build fails to open it, imports.ScanDir skips it), `Unread::MultipleGoBuild { nul_follows }`. Go quirks: `package p;;import "a"` imports nothing for go/build (parser stops at a lone `;`) but `a` for imports.ScanDir; the reader reads one more byte after a `/` that starts no comment; after a syntax fault imports.ReadImports reads on and refuses a later NUL, go/build does not; the index ScanDir counts an unreadable file as a file without imports. Scanning costs 1.7% more instructions; unquoting every string cost 2.7%, `contains(&b'\\')` is a memchr per import.

Recording the graph: the real `go list` runs against a made-up GOROOT (`src/` with a few tiny packages, `VERSION`, `src/go.mod` saying `module std`, and `pkg/tool/linux_amd64` linked to the real one, else "no such tool compile"). 0.12 s a run. So seeds can carry their own small GOROOT and the gate needs no Go. The go command keys the index of a GOROOT directory by the names, times and sizes of its files; the recorder still gives every run its own GOCACHE, because the build cache changes what go list prints (see golist.md). The recorder is root: an open error cannot be recorded, pin it by a unit test.

Plan for the new crate (name `golist`, not built yet): a `Files` trait (read dir, read file, is dir) so tests serve trees from memory and the server serves overlays; toolchain facts as a struct; patterns `./...`, `.`, dir, literal path, `builtin`, later `m/...` and `file.go`; output the JSON text of go list for comparison plus typed packages; "needs the go command" for what is not native (requirements until PR 4, the cgo types file).

Tools: `/tmp/breaks/run2.py` and spec `scan1.py` (scratch); `rsync` is not installed, copy repos with `tar --exclude=./target --exclude=./.git`. Do not run `record.sh` while a break run compares against the file it writes.
