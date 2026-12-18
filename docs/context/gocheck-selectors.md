---
name: gocheck slice 6, selectors
description: Read before the next checker slice (composite literals, calls, functions) or a recording
---

Thread "Build Go constants and checker types", 2026-12-09. PR 102 (`feat(gocheck): check selectors as go/types does`, merged 2026-12-09, main e3af3bf; the lead thread was told). `crates/gocheck/CLAUDE.md` (numbers, benchmark, break tally "Selectors") and `crates/gocheck/src/CLAUDE.md` ("Selectors", "Where Go does not come back", "Left out") hold the design. Only what they do not say is here. gocheck.md, gocheck-types.md, gocheck-shapes.md and gocheck-faces.md have slices 1 to 5.

API changes other crates meet:
- gocheck: `FileInfo::selection(Id<SelectorExpr>) -> Option<&Selection>` (Go's `Info.Selections`). Still `Unchecked` for composite literals, index expressions, type parameters, built-in calls, calls of function values, functions, imports.
- gotypes: `lookup_any_case` (Go's lookup with `foldCase`), `SelectionKind::MethodExpr` with its text in `selection_string`.
- `Unchecked::Deep` now also means: two aliases (an interface and a struct) hold each other without end. Go 1.27's `validType` overflows its stack there, which would kill gopls. rgopls declines in 0.06 s.

State that must go on:
- Gate files: `recorded.tsv` 607,452 bytes (774 packages by hand at two versions), `random.tsv` 662,400 bytes. Limit 1,000,000 each.
- Recorder answer has eight parts (selections are the eighth). The recorder always records through child processes (`survive.go`, flag `-from`): a child that dies of a stack overflow gives its package the answer `overflow`. Its stderr is dropped unless it fails another way. 100,000 packages take 38 s now.
- `checker.rs` is still at 494 of 500 lines.
- Without function declarations only interfaces have methods: no pointer receiver, no named receiver. What needs them is listed as left out and must come back with functions: `cannot call pointer method`, `invalid method expression`, the receiver's name in a method expression, the `addressable` argument that matters.

Go facts that reading the source did not give:
- A field found through a pointer is a variable also when `x` is a value (`(&s).f`).
- An expression checked twice (a constant that inherits its value) keeps the last selection. `(*struct{ f [iota + 1]int })(nil).f` in a const group shows it.
- Go 1.27 panics (`Named.Underlying` assertion) when a lookup goes through an embedded field whose type is still being declared: `type S struct { f int; g [T.f]int }; type T struct{ S }`. The checker says `stuck`.
- Go 1.27 overflows its stack on `type T = interface{ U }; type U = struct{ y V; T }; type W struct{ U }; type V struct{ x *T }`. It needs `V`: without it Go reports the alias cycle.

Lessons:
- The guard's duplicate check (64 tokens) also fires on two exhaustive `match` lists of `Built` kinds in two files. Use `if let ... else if let` for two kinds of many.
- A recording that ends early (fewer lines than asked) means Go died. `wc -l` every recorded file before trusting "all agree". The comparison script printed "1 of 7,531 differ" for the cut-off last line.
- Random selectors hardly ever resolved (3 to 5 of 1,150 answers) until the generator wrote coherent files (`selectingDecls`: types over a few names, variables of them). Check how many random answers exercise the new thing before trusting a large run.
- In `/tmp/cgs3/run.sh` the `work` column is `[new, main]`, and a declined check prints `usize::MAX` per round. A new case reads as declined on main, which is right.
- `git checkout <file>` to undo a trial edit also undoes the slice's own uncommitted edits to that file. Commit locally or copy first.
- Scratch tools were in /tmp and are lost: `rec.sh`, `one.sh`, `big5.sh`, `/tmp/brk/{run.py,manual6.py,big.py}`, `/tmp/cgs3/run.sh`, `/tmp/s6/ov/try.sh` (Go's answer or crash for files, with a timeout).

Next slices, in Go's order: composite literals and index expressions, built-in calls, functions and statements (brings methods with receivers), imports, type parameters.
