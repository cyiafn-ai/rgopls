---
name: rgopls hover on expressions
description: Read before the next hover slice (type-switch cases, constants, names) or a request that reads types
---

Lead thread, 2026-12-13. PR 146 (doccomment Markdown) is merged, main f78642e. PR 147 (`feat(rgopls): answer textDocument/hover on an expression as gopls does`, slice A2; merged, main ef5f011; plan doc updated for 146 and 147). Rules and break account: `crates/rgopls/src/golang/CLAUDE.md` ("Hovers of expressions"), `golang/hover/CLAUDE.md`, `serve/CLAUDE.md`.

What is built (PR 150 replaced `file_type_string` by `gotypes::Spelling`: see rgopls-hover-var.md):
- `gotypes::file_type_string(store, typ, this, renamed)` = `types.TypeString` with x/tools' `FileQualifier`; `renamed` = (import path, name) of the file's imports whose name is not `_`, the last one wins, `.` gives no qualifier. `Qualifier::Called(PkgId)`. Additive; the type checker thread owns gotypes and should be told.
- `golang/hover/` is a directory: `mod.rs` (`of(file, info, Types {store, pkg}, selection)`), `told.rs` (`Told`, `Detail` with all five hoverKind values, `Form {detail, markdown, link_target}`, `Told::text(form)` = `formatHover`, Structured is JSON), `expr.rs` (`description` = `astutil.NodeDescription`, `typed`).
- `serve/lookup.rs::in_checked(server, &asked, |file, info, view, held| ..)` gives `(Read<Option<T>>, Held)`: the one start of definition, references and hover. Use it for every new request that reads types; the gate's duplicate check fires at about 60 tokens of a shared prologue.
- `checking::held`, `Held::pkg()`.
- Recorder group `hoveredexpr` (`dump/hoveredexpr.go`, 21 sessions, 803 kB): all-places sessions (base, dot import, blank import, two named imports) and format by detail sessions.

Proof: 21 seeds equal; 5,000 random sessions: 7,946 of 13,437 hovers gopls shows are the same (all 2,422 expression hovers); refused: names 4,754, package names 521, imports 223, type-switch cases 52, constants 40. 57 faults: 46 caught, 1 no compile, 10 change no answer. Speed (keystroke + hover, rgopls / gopls): 0.22 / 1.67 ms for 100 functions, 3.45 / 18.84 for 2,000; peak 6 MB / 129 MB. Marker tests: still only `hover/return.txt` of the hover tests passes (30 need hovers of names); `passing.txt` stays at 33.

Lessons:
- To hit a non-name expression ask at a byte no child reaches (operator, `[`, `func`, a blank inside): FindByPos ends are inclusive.
- Go's `ast.Inspect` does not call back with nil for a node it was told not to enter.
- An all-places seed session per detail level caught what hand-picked asks missed.
- Clippy: `similar_names` (`typed` beside `types`), `type_complexity` on a nested Result of a tuple (name a type alias), `too_long_first_doc_paragraph`.

Next: type-switch cases (`hoverTypeCase` needs a pointer type made on a shared `&Store`, AssignableTo, method sets, the scope of another package), constants (`hoverConstantExpr`, Unicode rune names), then names with objects (`format.Node`, doc comments, links, sizes): the last unlocks the 30 marker tests.
