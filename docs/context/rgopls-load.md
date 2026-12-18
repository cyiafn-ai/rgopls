---
name: rgopls packages of a load (B4 part 2)
description: Read before touching crates/rgopls/src/load, go/packages facts, or the `listed` recorder
---

Lead thread. B4 part 1 = PR 83 (lsptypes decodes `go list -json`, see lsptypes.md). Part 2 = PR 85 (branch `claude/packages-load-681282022530`; merge state in port-progress.md): `load::list(request) -> Result<Loaded, String>` is what `packages.Load` gives gopls. `Loaded { packages, imports: Vec<Vec<Import>>, roots, sizes }`, packages sorted by ID. The server still reads only `roots.len()` and logs `rgopls: packages that the go command lists are not built yet`. Rules and Differences are in `crates/rgopls/src/load/CLAUDE.md`; this note keeps what is not there.

Next (lead's order, not confirmed by the owner): gopls `buildMetadata` and the metadata graph in the server (`packages=N` log, workspace packages, diagnostics of list and parse errors), then syntax-only features toward the first passing marker tests, then `golist` in place of the real `go list` where it answers.

go/packages facts (x/tools pinned by gopls v0.24.0):
- A failing `go list` of a named `.go` file is an answer (empty list). A file listing errs only for `flag provided but not defined`, a killed command, or output that is no JSON.
- Packages of one response are sorted by ID, and `runContainsQueries` asks for a file's packages in that order: the sort is observable in the roots of a `file=` query.
- Build flags stand twice in list commands and not in `go env`.
- Go walks a map of two starting at the second entry about once in eight: the import ring seed has two answers (recorder `sways` loads until both show, seed holds both with `or`).
- `appendUniqueStrings` accident: GoFiles and CompiledGoFiles share memory when the command named no compiled file; with spare capacity a second listing's files overwrite each other. Depends on allocator size classes. Not emulated, documented as a Difference; the random generator keeps clear (Go files and cgo files together 0, 1, 2 or 4).
- `filepath.SplitList("")` is empty; `filepath.Abs` of a relative GOPATH entry starts at the process's working directory.
- A `null` in `DepsErrors` crashes gopls (left out in rgopls); a non-absolute `Dir` is `log.Fatalf` (an error in rgopls).

Recorder: `record.sh listed` (dump files `listed.go`, `listedseeds.go`, `listedrandom.go`, `bench.go`); seeds go to `src/load/listed.tsv` (206); compare with `RGOPLS_LISTED=<file> cargo test --release -p rgopls --lib listed_agree`. 20,206 recorded loads agree. The recording is not time-sensitive (cargo may run meanwhile). Verify skill: `scripts/go-answers.sh` prints the file `listing` beside it; session `sessions/listed.jsonl`; drives in `features/documents.md`.

Proof: 164 of 165 breaks caught; the survivor (cleaning in `absolute`) changes no answer because every caller joins.

Lessons:
- A break that survives the seeds may still be observable: removing the sort by ID survived, and the 20,000-load replay then showed 155 differences. Run the big replay before deleting "dead" code, then add the seed.
- Count differences with `grep -o '[0-9]* of [0-9]* records differ'` only; a plain grep prints the whole panic line.
- `cargo test` takes one positional filter: pass more after `--`.
- Profiling recipe: `CARGO_TARGET_DIR=/tmp/x CARGO_PROFILE_RELEASE_DEBUG=1 CARGO_PROFILE_RELEASE_STRIP=false cargo test --release -p rgopls --lib --no-run`, then `valgrind --tool=callgrind --callgrind-out-file=F BIN test::name --nocapture`, `callgrind_annotate --inclusive=yes F`.
- Lints met: multiple inherent impls, `partial_pub_fields`, excessive nesting, `type_complexity`, `option_if_let_else`, `wrong_self_convention`, `map_err_ignore`, `format_push_string`, `unwrap_in_result` in a test helper.

Measured (lowest median of five): a load of 200 packages 3.7 ms against 4.4 ms for go/packages, an empty load 2.6 against 3.0 (three starts of the stand-in go are all of it). In process 242 real packages (258 KB) read in 2.1 ms, three fifths in lsptypes decoding. `gopath::Base` (join plain names to one cleaned directory) cut the reading's instructions by 11%. Known next speed step: lsptypes decodes member names to strings before comparing.
