---
name: golist workspaces with requirements (PR 86)
description: Read before wiring workspaces into the server, building replace, or changing modgraph.rs, sums.rs, tidy.rs
---

Thread "Build package loading", 2026-12-09. PR 86 `feat(golist): list a workspace whose modules require modules` (merged, main 4b8ab41). Decisions are mine, not confirmed by the owner.

What it answers: a go.work workspace whose modules have `require` lines, where the go.mod of every module of the graph is in the module cache with a hash. Else `NeedsGo::Download` (a .mod or dir missing) or `NeedsGo::Sums` (hash in no file). `NeedsGo::WorkRequires` is gone. Server: nothing new, pass GOWORK, run go on any `NeedsGo`.

Deferred (mine): the marker workspaces require a made-up version with GOPROXY off or a `file://` dir. To answer them `Request` must say no server can be asked (3 loads). Order next: local `replace` (4 loads), then that.

Go 1.27 facts (briefing `crates/golist/CLAUDE.md`, "A workspace with requirements"):
- Import lookup knows only main modules first, then the graph. A main module beats a required version of its path.
- Graph roots are the mains sorted by path. `readModGraph` has a second reading for workspaces: a version higher than a main requires is read with what it names, to a fixpoint (`Reading::reload`). `hasDepsInAll` grows by each reloaded path.
- `keepSums` reads the whole graph (errors ignored) for any listing with a package in a module or an error outside std. A std-only listing does not.
- Cache first, hash second. go.work.sum: first `h1:` decides. Without one, every `h1:` of the members' go.sum must match. With GOSUMDB=off a missing hash is taken and go.work.sum written.
- Direct: a non-indirect line in any member, or a main package imports from the module (test files too).
- Import from a module whose go.mod the graph did not read: error `imports X from implicitly required module`, not for a test file's import, last import wins, the package's own error wins.
- A too-new dependency stops only when an import needs the graph. If a missing module comes first in BFS order, go lists with a package error instead. golist says Download whenever a workspace graph downloads.
- `initGoSum` with a hash file that is a directory: first call errs, later calls go on with what was read. golist declines (`Stops`), seed with `declined=`.

Proof: 515 seeds (234 seeds, 32 outside, 131 work, 77 files, 41 godebug), 119,990 edited records in four recordings (603 to 606), real workspace 183 packages equal, 137 breaks in three rounds. Marker loads 461 of 470 (8 declined: 4 replace, 3 Download, 1 Unpruned; 1 cgo). 46.8 ms against 74.3 ms warm go list, 7.0 against 28.2 MB.

Lessons:
- A new seed's random edits found an older single-module fault (a module requiring its own path plus its cache dir as a pattern). New seeds pay twice.
- Breaks showed five pieces of dead code (tests the selection already makes, shortcuts for an empty graph). Remove, then measure: 0.007%.
- Callgrind counts of one binary differ by up to 0.18% (hash map seeds). Take the lowest of three.
- A seed meant for a break can be caught by another path (the import lookup reads the graph first). Run the break against the seed before trusting it.
- `modules.rs` hit the 500-line limit: `path_in_cache` moved to `roots.rs`.
- `GOTOOLCHAIN=go1.27.0` with GOSUMDB=off cannot verify the toolchain: put the 1.27 `go` binary first on PATH.
- Recordings made before a recorder rule changes go stale. Compare only recordings made with the final rules.
- `/tmp/cmp.sh <tsv>`, `/tmp/showdiff.py` and the break tool `/tmp/breaks/run3.py` are scratch and may be gone.
