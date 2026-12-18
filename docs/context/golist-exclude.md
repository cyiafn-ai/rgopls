---
name: golist exclude lines and the lax go.mod reading
description: Read before changing drop_excluded, gomod::parse, gomodfile Kind::Lax, or exclude.txt
---

Thread "Build package loading", 2026-12-09. PR 103 `feat(golist): take the exclude lines of go.mod as the go command does`. Decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md`, "Exclude lines" and "A go.mod file with errors".

Go 1.27 facts (source `cmd/go/internal/modload/modfile.go`, `init.go`; each held by a seed of `exclude.txt`):
- `goModSummary` drops, from every go.mod it reads (dependency, replacement directory, other workspace member), each requirement on a version that any main module excludes. Nothing takes its place: an import only reachable through it is `no required module provides package`.
- `rootsFromModFile` drops a main module's own excluded requirement. A module alone then stops at the end of the load (`updates to go.mod needed`); a workspace does not stop.
- The dropped requirement is no repeated root either (`hasRedundantRoot`), so Go files on the command line are read first (`FilesStop`).
- Exclude lines of a dependency count for nothing. A version not in full is asked of a server (`Directive("exclude")`); wrong major is a parse error.
- `ReadModFile`: when `Parse` of a main go.mod fails, Go runs `ParseLax` with its fixer, and if that is sound and its go line is newer than the toolchain it says "requires go >=" and not the errors. Lax keeps only module, go, require, retract, ignore lines; `go 1.28.0-x` and `v1.28x` count as 1.28 (and the token is rewritten); a go line in a block or none gives no version.

Code: golist `gomod::{as_written, roots -> Requirements, drop_excluded, parse, versions}`, `Module::excludes`, `Mains::{excludes, needs_change}`, `summary` in `modules.rs`, `check_requirements` in `tidy.rs`. gomodfile `Kind::Lax` in `collect.rs`, `word::lax_go_version`, `File::parse_lax` (Go's ParseLax, no fixer) and `File::parse_main_lax`; its recorder's rules answer has a third part `lax` (244 seeds).

Proof: 748 seeds (57 in `exclude.txt`), 179,996 edited records in six recordings (seeds 1111, 1121 `-base exclude`; 1112, 1122 all; 1113, 1123 `-base work`), 109 breaks (3 equivalent), gomodfile 120,000 texts equal in three readings, survey 31 of 38, marker loads 471 of 472, ten cases within 0.09% of main, compose 1,381 packages 208.3 ms against 265.1 ms warm go list, 24.1 against 91.9 MB.

Lessons:
- A break that passes 40,000 records is not proof of dead code. I removed the drop of a lone module's excluded root on that ground; the next 90,000 records showed 4 differences.
- Never run the golist recorder twice at once, not even `-seeds`: every run clears `/tmp/rgopls-golist`. It killed a running recording and wrote an empty seeds file.
- `target/release/examples/bench` is shared by golist and gomodfile: building one overwrites the other (markerloads then read benchmark lines as a listing).
- A seed with a version not in full (`retract [v1.0.0, bad]`) records the words of a failed server request. Keep such versions in `declined=` seeds only.
- gomodfile's benchmark showed 3 to 13% slower rows for unchanged code (binary layout; two runs of one binary differ 5%). A scratch example under callgrind settled it: same instructions.
- `golist::NeedsGo::DependencyGoMod` exists because dependencies' go.mod files are parsed strictly. `File::parse_lax` can now replace that: a small next slice (needs mutator edits that only lax accepts).

Next (order mine): dependencies read with `parse_lax`, `replace` with a version (syncthing, loki, traefik), `toolchain` line under GOTOOLCHAIN=local (cli, traefik), vendor, go.work replace.
