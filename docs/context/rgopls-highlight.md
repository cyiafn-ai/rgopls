---
name: rgopls highlights and requests that read types
description: Read before definition, references, hover or any request about a place in a checked package
---

Lead thread, 2026-12-12, PR 136 (merge state in port-progress.md). Rules: `crates/rgopls/src/golang/highlight/CLAUDE.md` (proof, break account), `serve/CLAUDE.md` ("Questions about a file", "Differences from gopls"). This note keeps what is not there.

Reuse for the next request about a place:
- `serve::checking::package_of` = gopls's `NarrowestPackageForFile` (asks the go command about a file without a package first), returns `Held` with what gocheck found.
- `Typed::inspect` (typecheck): a check keeps the checker's findings for the package asked for and for packages with an open file; a closed package costs one more check, then stands.
- `serve::lookup::selection` = gopls's range-or-position rule; `golang::find::innermost` = `Cursor.FindByPos`, `find::inspect` = `ast.Inspect`.
- `recorded::compare_partial` compares records where the code declines some inputs (answer returns `Option`), with a bound on `unanswered` (highlight seeds: 22 of 338, generic texts; lower it as gocheck slice 14 lands).
- `gosyntax::literal::unquote_first`, `golang::fmtstr` (x/tools fmtstr).

gopls facts (v0.24.0): `highlightLoopControlFlow` highlights a branch when `b.Label == nil || Uses[b.Label] == Defs[label]`, so in an unlabelled loop a branch to an undeclared label counts (nil == nil). `highlightSwitchFlow`'s second pass wants `break`. A function, type or constant use is kind 1 (text); only variables get 2/3, and a parameter in its list is 1. gopls writes highlights in Go map order; the recorder and `lsp-same.sh` sort.

Proof: 146,336 selections of 3,471 files equal (166 declined); 5,022 quiet sessions: 4,680 equal, 301 analyzers, 39 `//line` decline, 2 tie order. A recording made while cargo ran had 3 sessions that a quiet one did not repeat. Breaks: 195, 175 caught, 4 simplified code, 16 harmless. Speed (keystroke + highlight): 100 functions 0.34 ms vs 2.32; 2,000 functions 3.58 vs 17.05; 20 files x 100 2.87 vs 9.39.
Marker tests: 21 pass (new: highlight/controlflow, highlight_kind, issue68918, issue79335, switchbreak, symbol/generic). Still failing highlight tests: asm, highlight.txt, highlight_printf, issue60435 (need generics, std imports or assembly).

Flaky selection seed test, solved here: the stand-in go script appends one line per command to `golog` with the shell's printf, which writes a line over its buffer in parts; the two commands of a load run at once and mixed their 20 kB lines (deep.go overlay). `serve/tests/places.rs::stand_in` rewrites the script to write the line to `golog.$$` and append with `/bin/cat` (PATH holds only `go`). The recorder's script is unchanged, so a recording could hold a mixed line: if a seed re-recording ever differs only in the go log of an overlay load, record again.

Lessons: a `sed` that swaps a count (`Ok(20)` to `Ok(22)`) hits other tests with the same count: edit by line. A shell command whose text holds `rm` inside `sh -c` is refused by the safety check: recipes clear with `: > file` and leave files. The verify recipe drives can be run from a script built from the recipe's sh block (36 drives, 6 recipes, about 3 minutes).

Next slices that reuse this: definition, references, hover; the four type-error analyzers; caching parsed files per stamp (every file is parsed again per check and per highlight).
