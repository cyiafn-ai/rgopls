---
name: gofmt printer (tabwriter, buildconstraint, doccomment, gofmt)
description: Read before using or changing the gofmt crates, or continuing the printer work
---

Thread "Build gofmt printer", done 2026-12-08. Merged: PR 46 `crates/tabwriter`, PR 47 `crates/buildconstraint`, PR 50 `crates/doccomment`, PR 60 `crates/gofmt` (main 1b646c5).

API: `gofmt::{source, print_file, Source, Config, Mode, FormatError, TooDeep}`. `source` is `format.Source` (import sorting, partial sources), `print_file` is `printer.Config.Fprint` for a file, with syntax errors or without. Also: `buildconstraint::parse_start`, `gosyntax::ast::children`, `gounicode::trim_space_end`, `stopwatch::{grow, files}` (benchmarks of gosyntax, gomodfile and gofmt use them; gobuild, gobig, goconstant and gotypes still have their own loops).

Not ported, for whoever needs it: one node as a root (`format.Node`: gopls prints declarations and expressions for hover and code actions), `SourcePos`, `ast.FileExports`. A node root goes beside `decls::file` and needs recorded answers for such roots; they are what proves `set_comment` (node comments), which today only runs inside `node_size`. Speed idea not done: a doc comment that needs no rewriting is still parsed and printed again (a seventh of printing).

Design: `ast.SortImports` is an overlay `imports::Sorted`, never a changed tree. `printer/deep.rs` measures the stack by the address of a local: shallow attempt on the caller's stack, else a scoped thread sized by the tree's depth. Go's code for trees no parser makes is removed and listed in `src/printer/CLAUDE.md`; "What no test shows" there names the kinds of lines a deliberate mistake passes in.

Proof: equal to Go on 616,156 records (4 x 150,000 random, all 8,078 std files twice) and 2,940 seeds. Last round of one-line mistakes on the final code: 2,296, 32 no compile, 2,024 of 2,264 caught, 240 pass. Format 2.2 to 2.6x faster than go/format, print 1.9 to 2.5x, peak memory 13.1 MB against 47.0 MB on a 2.6 MB file.

Mutation tooling (scratch in /tmp/mut, rewrite if gone): `gen.py` makes one-line mutants as JSON (file, line, old, new); `run3.py` applies each on a repo copy (/tmp/w0..3, own target dir), runs `cargo test --release -p gofmt --lib` under `CARGO_PROFILE_RELEASE_LTO=off CODEGEN_UNITS=16 OPT_LEVEL=2 INCREMENTAL=true` and `RUSTFLAGS="--cap-lints warn"`, then a survivor on 100,000 records with `RECORDED_SHORTEST`; the shortest records go into the recorder's `found.go`. 2,300 mutants take 20 minutes on 4 cores.

Lessons:
- Survivors were mostly sizes on a limit (one-line bodies at 100 columns, one-field structs at 30, list alignment at ratio 2.5 and size 40) and trees with syntax errors. `tools/gofixtures/sweeps.go` writes one declaration per size around each limit; check what the size really is (a string literal counts its quotes: the first list sweep was off by two and caught nothing).
- A simplification justified by "the parser always sets this" must be run on the records with syntax errors: removing a guard of `indent_list` passed all seeds and failed 3 of 616,156 records.
- A spec's line comment exists only as `; /* c */;` on one line.
- Every test needs a time limit (`tests::limited`, 30 s): sort and printer mutants hang.
- Seeds file must stay under 1 MB (`large_include_file`).
- `gosyntax`'s `extent::step` must stay `#[inline(never)]`: inlined, the compiler loads every arena's bounds before the first step (15% of printing).
- `cargo xtask check` runs `--locked`: run a plain `cargo build` after adding a dependency, and `cargo fmt --all` before the gate.
- Merging main with uncommitted work: `git stash -u`, `git merge origin/main`, resolve, `git stash pop`, one commit. Check main for helpers that landed meanwhile.
- PR numbers are shared with other threads: never write a number into a file before the PR exists.
