---
name: golist godebug lines (PR 84)
description: Read before changing godebug.rs, moving to a new Go version, or wiring loads with GODEBUG settings
---

Thread "Build package loading", 2026-12-09. PR 84 `feat(golist): check godebug lines as the go command does` (merged, main 7413d1a). Decisions are mine, not confirmed by the owner.

What it answers: `godebug` lines of go.mod and go.work and `//go:debug` lines above a package clause, checked with Go 1.27's table (`crates/golist/src/godebug.rs`: `KNOWN` 50 names, `REMOVED` 9, `check` is Go's `CheckGodebug`, `build_error` is `checkDirectives` plus `reportCmd`'s path shortening). gobuild: `Package::debug_lines: Vec<DebugLine>` (part, text, position) replaces `go_debug`. golist's `Build::ChecksGoDebug` is gone.

Declines: with a toolchain that is not Go 1.27 (`is_known_to`), `Directive("godebug")`, `WorkDirective("godebug")`, `GoDebug(path)`. A wrong line of the main go.mod is `Stops`, of go.work `WorkStops`. For a new Go: record `godebugs.tsv` again (`go run . -godebugs`), fix the table until `tests/godebug.rs` passes, change `TABLE_GO`.

Go 1.27 facts:
- gopls's field list has no `DefaultGODEBUG`, so a valid line changes nothing.
- go.mod lines are checked only outside a workspace. In a workspace only go.work's lines count, a member's wrong line is ignored. A required module's lines are never checked.
- modfile refuses a comma in a godebug line at parse time, so "contains comma" only shows for `//go:debug`.
- `multipartfiles` is only a comment in Go's table. I had it as a setting, and only recording Go's own table found it.
- Build order: binary-only, then `//go:debug` check, then SWIG, then "no Go files". A wrong line with SWIG files gives the line's error, not a SWIG run.
- `ParseGoDebug`: no space or tab after `//go:debug` means another directive (key ""), unless the trimmed text is exactly `//go:debug`. Two such "other" comments are `repeated //go:debug for `. `//go:debugx ` with a trailing space is `missing key=value`.
- Go strips every carriage return from a `//` comment first, so `//\rgo:debug x=1` is a directive.
- `reportCmd` replaces the package dir and each ancestor by its path from the cwd by text, not by path: cwd `/m/sub` turns `/m/subway/z.go` into `.way/z.go`.

Proof: 449 seeds (231 seeds, 32 outside, 68 work, 77 files, 41 godebug; `-seeds godebug`, `-base godebug`), 69,978 edited records equal in four recordings (6,026 with Go's `//go:debug` error), table 309 answers, 101 breaks in three rounds. Marker loads 463 of 473 equal (456 of 471 before), 9 declined (4 WorkRequires, 4 replace, 1 Unpruned), 1 cgo difference.

Speed lesson: reading every comment above a package clause in full cost 0.3% of a listing (a doc comment is one comment per line, about 1,500 files). Looking at the third byte first brought it to 0.05%. The cost was found by counting instructions with the loop cut out (`.take(0)`), since release binaries have no symbols. `Comment::text` now skips its scan when `carriage_returns == 0`.

Lessons:
- `git stash` leaves untracked files in place, which is fine for moving work onto a new main.
- After a PR merges GitHub deletes the branch: a `--force-with-lease` push then fails with "stale info". Run `git fetch origin --prune` and push plainly.
- A record cannot hold the directory it is made in (workers differ), so text rules about that directory need a unit test.
