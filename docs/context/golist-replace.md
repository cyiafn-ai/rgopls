---
name: golist replace lines (PR 91)
description: Read before wiring golist into the server, building versioned or go.work replace, or changing replace.rs
---

Thread "Build package loading", 2026-12-09. PR 91 `feat(golist): list a module with replace lines as the go command does` (merged 2026-12-09, main 810a522). Decisions are mine, not confirmed by the owner. The Go facts are in `crates/golist/CLAUDE.md`, section "Replace lines".

What it answers: a `replace` line of go.mod whose right side is a directory, for one main module and for workspace members, with or without a version on the left. Declined: `=> path version` and odd lines (`Directive("replace")`), go.work `replace` (`WorkDirective`), `exclude`, a right side that is no directory (`NeedsGo::Replacement(dir)`, new), a directory without a go.mod that the strict parser reads, only where a main module has a `require` line (same reason, first such dir), two lines that clash or one dir for two modules (`Stops`, `WorkStops`).

API: `Required::replace: Option<Replaced>`, `Module::replaces: Vec<Line>`, exports `Replaced`, `Line`, JSON member `Replace`. New files `src/replace.rs`, `src/summary.rs` (split from modules.rs). Server: nothing new, run go on any `NeedsGo`.

Older faults fixed in the same PR (found by random edits of the new seeds): a main module requiring its own path at two versions (`requires_itself_twice`), a dependency whose go.mod requires the main module (`Spot::NamesMain`), no module path element starts with a dot, a wrong godebug line stops go before the module path check (`stops_first` in gomod.rs).

Proof: 595 seeds (237 seeds, 32 outside, 131 work, 77 files, 41 godebug, 77 replace), 89,996 edited records (seeds 704, 705 `-base replace`, 706 `-base work`), 123 of 126 breaks caught and 3 equivalent, real module 182 packages equal. Marker loads 468 of 473 (3 Download, 1 Unpruned, 1 cgo). 54.2 ms against 85.2 ms warm go list on a slow machine, 6.4 against 29.4 MB, other cases same instructions within 0.03%.

Lessons:
- Measure the marker loads before the final recordings. The first rule declined every replacement dir without go.mod, and gopls's own data (`rename/packagedecl.txt`) replaces a module nothing requires by a package dir. That cost a full round of recordings and breaks.
- Every decline must be computable by the recorder from file text. Where Rust and the recorder check two conditions in another order, edited records differ: keep the order the same on both sides (text of all lines first, then directories; go.work directives before clashes of members).
- A reason with "no rule" in the recorder is safe only while no seed makes edits reach it. Seeds with `require local/x` plus a replace line made edits reach `Requirement`; the recorder now has `unplaced`.
- Each new seed changes the random stream. The last 70,000 records before the final rules still found 9 differences. Record again after every seed or rule change, and compare only recordings of the final recorder.
- A seed must have exactly one reason, or the recorder refuses it. `go mod edit -json <file>` is the oracle for the strict parser.
- Go takes a file as a replacement "directory" (only `Stat`). golist declines it.
- Break runs: unused names are compile errors here, so write a break as `x || true` or `if false {..}`. `/tmp/breaks/run4.py` reports timeouts apart.
- Tools in /tmp (may be gone): `find.py` (differing record numbers by halving), `each.py`, `mat.py` (write a record out and run go), `rp-record.sh`, `rpstats.py`, `cg3.sh`, `rp-bench.sh`.

Next (order mine): a `Request` that says no server can be asked (3 marker loads), `...` without modules, GOPATH packages, go < 1.17 (1 load), lax go.mod parsing, vendor, versioned and go.work replace, a cache of scanned directories.
