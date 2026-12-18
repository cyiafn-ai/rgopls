---
name: what gopls asks go list in the marker tests, measured with tools/markerloads
description: Read before choosing the next golist slice or wiring golist into the server (B4)
---

Thread "Build package loading", 2026-12-09. Measured, not guessed: a stand-in `go` on PATH logs every go command of reference gopls v0.24.0 over the 408 marker tests (402 pass, 6 skipped) and asks golist for each load.

How: `crates/golist/tools/markerloads` (committed with PR 76; the head of its `main.go` has the commands). Build it as `/tmp/markerloads/bin/go`, set `MARKERLOADS_LOG`, `MARKERLOADS_GO` (the go 1.27 binary itself, `/root/go/pkg/mod/golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64/bin/go`, because gopls sets GOTOOLCHAIN=local) and `MARKERLOADS_BENCH` (`target/release/examples/bench`), run `PATH=/tmp/markerloads/bin:$PATH GOTOOLCHAIN=go1.27.0 target/release/examples/run third_party/gopls/marker/testdata /tmp/refgopls/gopls` (about a minute), then `/tmp/markerloads/bin/go summary`. Reference gopls: `GOTOOLCHAIN=go1.27.0 GOBIN=/tmp/refgopls go install golang.org/x/tools/gopls@v0.24.0`. A load is a `list` with `-json` and patterns after `--`; `list -m -json` (20 calls) is a module listing and no load.

What gopls runs (counts move a little from run to run): about 3,600 go commands: `list -f` of `unsafe` for build settings (GO111MODULE=off), `mod`, `env`, `version`, `clean`, and 471 loads (`list -e -json=... -compiled=true -test=true -export=false -deps=true -find=false -buildvcs=false -pgo=off -- patterns`). No load has `-overlay`. Every load runs with GO111MODULE=auto, GOFLAGS empty, GOPROXY=off or a file proxy, GOWORK empty (off in a few). Patterns: `<abs dir>/... builtin` 294 (module or workspace), `./ builtin` 147 (no go.mod), a directory 13, import paths 12, a Go file 5. GOOS/GOARCH vary per call.

Result with PR 73: 291 equal, 1 different, 186 declined (147 of them folders without go.mod).

Result with PR 76 (listings without modules): 439 equal, 1 different, 31 declined:
- 21 `Workspace` (go.work; some with GOWORK=off, where Go ignores the file: Request needs to know GOWORK).
- 5 Go files as patterns (`command-line-arguments`), 2 `godebug` directive, 1 `//go:debug`, 1 `Unpruned`, 1 `replace`.
- The 1 difference: a cgo file that the cgo tool refuses (`cannot rename import "C"`). golist says only `<cgo>` and cannot know the tool's error, which also takes CompiledGoFiles from importers. Rule for the server (mine): when a package outside GOROOT has `Compiled::Cgo`, run the go command for the load.

Result with PR 78 (workspaces without requirements): 451 equal, 1 different (the cgo one), 19 declined: 5 Go files as patterns, 5 godebug (2 in go.work, 2 in go.mod, 1 `//go:debug`), 4 `WorkRequires`, 4 `replace` (3 in a module of a workspace), 1 `Unpruned`.

Result with PR 81 (Go files as arguments): 456 equal, 1 different (the cgo one), 14 declined: 5 godebug (2 `WorkDirective`, 2 `Directive`, 1 `//go:debug`), 4 `WorkRequires`, 4 `replace`, 1 `Unpruned`. The 5 file loads name one file by its absolute path from the folder, GO111MODULE=auto, GOPATH set.

Result with PR 84 (godebug lines): that run had 473 loads: 463 equal, 1 different (the cgo one), 9 declined: 4 `WorkRequires`, 4 `Directive("replace")`, 1 `Unpruned`.

Result with PR 86 (workspaces with requirements): that run had 470 loads: 461 equal, 1 different (the cgo one), 8 declined: 4 `Directive("replace")`, 3 `Download` (a workspace that requires a made-up version, GOPROXY off or a file proxy without it), 1 `Unpruned`. `summary` fails on a log file under 2 bytes: move such files away first.

Result with PR 91 (replace lines with a directory): that run had 473 loads: 468 equal, 1 different (the cgo one), 4 declined: 3 `Download`, 1 `Unpruned`. All replace loads are answered.

Result with PR 94 (`Request::proxy`): 473 loads: 471 equal, 1 different (the cgo one), 1 declined (`Unpruned`). The stand-in runs the bench in its own environment, and the bench makes `Proxy` from GOPROXY, GONOPROXY and GOPRIVATE.

Result with PR 98 (a main module older than Go 1.17): 473 loads: 472 equal, 1 different (the cgo one), none declined. No marker load is left to gain; the cgo one needs the go command by design. What a folder without go.mod looks like to Go: one package `_/<abs dir>`, std imports, errors `no Go files in`, `cannot import absolute path`, `use of internal package`, a syntax error. Details of that slice are in golist-without-modules.md.
