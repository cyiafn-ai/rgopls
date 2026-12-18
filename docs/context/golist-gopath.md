---
name: golist GOPATH mode
description: Read before changing gopathfind.rs, gopathmatch.rs, gopathmode.rs or the recorder's gopath.go
---

Thread "Finish native go list edge cases", 2026-12-12, PR 131 (the owner chose it on a decision card). Design decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md` "### GOPATH" and "Races and a crash of the `go` command".

What it answers: without modules, packages found through `vendor` directories, GOROOT and each GOPATH entry (`gopathfind.rs`), and patterns with `...`, `all`, `std`, `cmd` (`gopathmatch.rs`, Go's MatchPackages). gopls asks `./... builtin` for a GOPATH view; that is native now. `Session::sources` is a shared `Rc<[String]>` (GOROOT's src first).

Declines that exist because Go itself races (each has a recorder rule in `gopath.go`): `ReadAhead` (new: a package whose load ends before its imports, with an import other than C/unsafe; real Go gave two answers in 4 of 6 runs), `Lost`, `VendorTwice`, `ImportComment`, `InGopath`, `EndlessBuild`.

With modules: a relative GOPATH entry is left to Go (`check_entries`); a `go.mod` in the first GOPATH entry gets Go's warning, also before an argument that is no Go file (`mains::init`, `warning_unread`). The last was found only by the first "final" recording.

Proof: 959 seeds (58 gopath.txt, 41 outside.txt); 139,993 edited inputs in four final recordings equal; 323,990 before them found the rules. Real GOROOT + two-entry GOPATH equal byte for byte for 8 pattern sets (put Go 1.27's bin first on PATH, or module.sh silently runs another Go). 122 breaks in three rounds. Cost: module unchanged, folder without module +0.5% instructions; real GOPATH folder 35.6 ms against 91.6 ms for go list.

Lessons:
- Never run two recorders in one `-work` dir, scratch seed runs included: I ruined a 40,000 run that way. Give each scratch tool its own dir.
- The same `-seed` does not reproduce inputs once any seed file changed. To recheck one record, write it as a scratch seed and build a recorder copy with `*seedsOnly != ""` replaced by `false`, so it is judged as an edited input.
- `cargo xtask guard` does not run clippy. Run `cargo clippy -p golist --all-targets` before long recordings, not after.
- Instruction counts shift with the shell environment: always count the old and new binary side by side in the same shell.
- The recorder's rules were wrong as often as golist: 5 of the last 6 differences were recorder rules (`collides`, `endsEarly` with the system, `losesImport` for a written path, `printed` in `workAnswer`, `askedInVain`).

Left: vendor with go 1.14 to 1.16 (rare, skipped). Go files in GOROOT or GOPATH (`InGopath` via `placed`) still go to Go.
