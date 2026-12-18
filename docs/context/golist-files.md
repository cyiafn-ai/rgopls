---
name: golist Go files as arguments (PR 81)
description: Read before wiring file loads into the server or changing named.rs or the recorder's named.go
---

Thread "Build package loading", 2026-12-09. PR 81 `feat(golist): list Go files of the command line as the go command does` (merged, main 32a300e). Decisions are mine, not confirmed by the owner.

What it answers: `go list a.go b.go` (gopls asks so for a file no package has, by absolute path): one package `command-line-arguments` (`golist::named::COMMAND_LINE`) of exactly those files, with `-test` its three test packages. An argument that is no `.go` name among Go files gets Go's one-package answer `named files must be .go files: <arg>` before any go.mod is read.

API: nothing new on `Request` (files are `patterns`). New `NeedsGo::FilesStop`. Files in a directory of GOROOT/src or GOPATH/src give `InGopath` (with modules too), a file that imports `command-line-arguments` gives `Pattern`. gobuild: `Package::import_named`, `Raw::read`.

What the server must do: pass GOPATH with modules too for a file load, run the go command on any `NeedsGo`.

Go 1.27 facts:
- Arguments are files when one ends in `.go` and is a non-directory. Then stops before go.mod: a missing file, a directory, `filepath.Dir` strings that differ (`a.go` with `/abs/m/a.go` stops).
- With modules: go.mod is read first (a module required at two versions stops there, an exact duplicate line or a self-requirement does not), then `ScanFiles` (stops on a NUL in the header or when no file counts; a file importing `C` counts only with the cgo tag, and `-tags=cgo` counts), then the walk whose roots are the sorted imports then sorted test imports. Tests of the roots are not walked. `C` stays a root.
- Without modules no `ScanFiles`: a NUL is the parser's error.
- go/build `UseAllFiles`: command-line order, `_` and `.` names never taken, a wrong `//go:build` is still an error.
- `internal` rule: the package stands at `DirImportPath(dir)`: the module whose root is the dir, else of the modules containing it the greatest path, else `.`. Test and xtest imports follow the same parent.
- Go 1.27 compiles the C, C++ and Fortran files of a cgo package for `-compiled` (`cgoCompileActor`), so a machine without gfortran gives `exec: "gfortran"` as the package error. The recorder drops such records. This strengthens the server rule: run go for a load with a cgo package outside GOROOT.

Proof: 414 seeds (237 seeds.txt, 32 outside, 68 work, 77 files.txt; `-seeds files`, `-base files`), 99,992 edited records equal (36,136 list the command-line package). Marker loads 456 of 471 equal, 14 declined (4 WorkRequires, 4 replace, 5 godebug, 1 Unpruned), 1 cgo difference. Speed: 40.6 ms against 74.6 ms warm go list for 190 packages, 6.9 against 28.9 MB; older cases within 0.14% instructions.

Lessons:
- `seeds.tsv` is at 926 KB of the 1 MB limit: new seeds go into another file.
- A seed without `declined=` is a base of random edits. None of its arguments may be something the recorder has no rule for once an edit drops the others (`a.go/...` beside a Go file gave 5 false differences).
- A break that walks more imports only shows when the extra import would cause a decline: a missing module without a go.sum line is only an error text, so give the seed a go.sum line with a made-up hash.
- markerloads `summary` fails on an empty log file of a call cut off at the end: delete files under 2 bytes.
- Never pipe a benchmark script into `head`: it kills the script.
